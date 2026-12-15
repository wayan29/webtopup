use std::future::Future;

use super::*;

mod lookup_input_tests {
    use super::*;

    #[test]
    fn lookup_rejects_empty_and_oversized_identity_before_database_access() {
        for invoice_number in [String::new(), "   ".to_string(), "I".repeat(129)] {
            assert!(guest_lookup_identity(&CheckGuestTransactionPayload {
                invoice_number,
                whatsapp: "081234567890".to_string()
            })
            .is_err());
        }
        for whatsapp in [
            String::new(),
            "1234567".to_string(),
            "1".repeat(21),
            format!("{}081234567890", " ".repeat(21)),
        ] {
            assert!(guest_lookup_identity(&CheckGuestTransactionPayload {
                invoice_number: "INV1".to_string(),
                whatsapp
            })
            .is_err());
        }
    }

    #[test]
    fn lookup_keeps_existing_phone_formats_and_boundary_lengths() {
        for (raw, expected) in [
            ("+62 (812) 3456-7890", "6281234567890"),
            ("081234567890", "081234567890"),
            ("12345678", "12345678"),
            ("12345678901234567890", "12345678901234567890"),
        ] {
            let payload = CheckGuestTransactionPayload {
                invoice_number: " INV1 ".to_string(),
                whatsapp: raw.to_string(),
            };
            let (invoice, phone) = guest_lookup_identity(&payload).unwrap();
            assert_eq!(invoice, "INV1");
            assert_eq!(phone, expected);
        }
        let payload = CheckGuestTransactionPayload {
            invoice_number: "I".repeat(128),
            whatsapp: format!("{}081234567890", " ".repeat(20)),
        };
        assert!(guest_lookup_identity(&payload).is_ok());
    }
}

#[tokio::test]
async fn checkout_voucher_error_escapes_message_markup() {
    let form = CheckoutPreviewForm {
        key: Uuid::nil(),
        target: "fixture-target".into(),
        whatsapp: "081234567890".into(),
        voucher_code: "BAD-CODE".into(),
        action: CheckoutPreviewAction::Review,
    };
    let quote = CheckoutQuote::fixture_default();
    let response = checkout_form_with_voucher_error(
        StatusCode::BAD_REQUEST,
        &form,
        "<img src=x onerror=alert(1)>",
        &quote,
    );
    let html = String::from_utf8(
        axum::body::to_bytes(response.into_body(), 8192)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("&lt;img src=x onerror=alert(1)&gt;"));
    assert!(!html.contains("<img src=x onerror=alert(1)>"));
}

#[tokio::test]
async fn checkout_form_escapes_alert_message_markup() {
    let quote = CheckoutQuote::fixture_default();
    let response = checkout_form(
        StatusCode::BAD_REQUEST,
        Uuid::nil(),
        "<svg/onload=alert(1)>",
        "target",
        "081234567890",
        "",
        &quote,
    );
    let html = String::from_utf8(
        axum::body::to_bytes(response.into_body(), 8192)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("&lt;svg/onload=alert(1)&gt;"));
    assert!(!html.contains("<svg/onload=alert(1)>"));
}

#[tokio::test]
async fn checkout_form_escapes_target_and_phone_values() {
    let quote = CheckoutQuote::fixture_default();
    let response = checkout_form(
        StatusCode::BAD_REQUEST,
        Uuid::nil(),
        "",
        "<img src=x>",
        "0812' autofocus onfocus=alert(1)",
        "",
        &quote,
    );
    let html = String::from_utf8(
        axum::body::to_bytes(response.into_body(), 8192)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("value='&lt;img src=x&gt;'"));
    assert!(html.contains("value='0812&#39; autofocus onfocus=alert(1)'"));
    assert!(!html.contains("value='0812' autofocus"));
}

#[tokio::test]
async fn checkout_lookup_alert_preserves_plain_text() {
    let response = checkout_lookup_form(
        StatusCode::BAD_REQUEST,
        "INV-TEST",
        "Periksa 8 < 10 & coba lagi.",
    );
    let body = axum::body::to_bytes(response.into_body(), 8192)
        .await
        .unwrap();
    let html = std::str::from_utf8(&body).unwrap();
    assert!(html.contains(
        "<p role='alert' tabindex='-1' autofocus>Periksa 8 &lt; 10 &amp; coba lagi.</p>"
    ));
}

fn submit_guest_checkout_fixture(
    fixture: &Fixture,
    method: Uuid,
    key: &str,
    target: String,
    use_flash_sale: Option<bool>,
    voucher_code: Option<&str>,
) -> impl Future<Output = Response> {
    let mut headers = HeaderMap::new();
    headers.insert("idempotency-key", key.parse().expect("UUID header"));
    create_public(
        headers,
        State(fixture.app_state()),
        Json(GuestCreatePayload {
            product_code: Some("CHECKOUT-TEST".into()),
            target: Some(target),
            whatsapp: Some("081234567890".into()),
            payment_method_id: Some(method.to_string()),
            server_id: None,
            email: None,
            use_flash_sale,
            voucher_code: voucher_code.map(str::to_owned),
            turnstile_token: None,
        }),
    )
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn guest_checkout_fixture_replays_one_order() -> anyhow::Result<()> {
    with_guest_checkout_fixture(async |fixture, method| {
        let pool = &fixture.pool;
        let submit_with_key = |key: &str, target: &str| {
            submit_guest_checkout_fixture(fixture, method, key, target.into(), None, None)
        };
        let key = Uuid::new_v4().to_string();
        let submit = |target: &str| submit_with_key(&key, target);
        anyhow::ensure!(submit("").await.status() == StatusCode::BAD_REQUEST);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM guest_transactions").fetch_one(pool).await?;
        anyhow::ensure!(count == 0, "invalid checkout created an order");
        let (first, concurrent) = tokio::join!(submit("fixture-target"), submit("fixture-target"));
        let status = first.status();
        anyhow::ensure!(concurrent.status() == StatusCode::CREATED, "concurrent checkout returned {}", concurrent.status());
        let first = axum::body::to_bytes(first.into_body(), 65536).await?;
        anyhow::ensure!(status == StatusCode::CREATED, "checkout failed: {status} {}", String::from_utf8_lossy(&first));
        let conflict = submit("different-target").await;
        anyhow::ensure!(conflict.status() == StatusCode::CONFLICT, "changed target reused the checkout key");
        let conflict_body: serde_json::Value = serde_json::from_slice(&axum::body::to_bytes(conflict.into_body(), 4096).await?)?;
        anyhow::ensure!(conflict_body["error"]["code"] == "IDEMPOTENCY_KEY_CONFLICT", "unexpected checkout conflict response");
        sqlx::query("UPDATE products SET price_basic=15000 WHERE code='CHECKOUT-TEST'")
            .execute(pool).await?;
        let replay = submit("fixture-target").await;
        anyhow::ensure!(replay.status() == status);
        let body: serde_json::Value = serde_json::from_slice(&first)?;
        let concurrent_body: serde_json::Value = serde_json::from_slice(&axum::body::to_bytes(concurrent.into_body(), 65536).await?)?;
        anyhow::ensure!(concurrent_body == body, "concurrent checkout returned a different order");
        let replay_body: serde_json::Value = serde_json::from_slice(&axum::body::to_bytes(replay.into_body(), 65536).await?)?;
        anyhow::ensure!(replay_body == body, "replayed checkout JSON differs");
        let invoice = body["transaction"]["invoiceNumber"].as_str().ok_or_else(|| anyhow::anyhow!("invoice missing"))?;
        anyhow::ensure!(body["paymentInfo"]["totalAmount"] == 13500, "unexpected total: {body}");
        let counts: (i64, i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM guest_transactions), (SELECT count(*) FROM guest_transactions WHERE invoice_number=$1 AND total_amount=13500 AND payment_status='waiting_payment'), (SELECT count(*) FROM provider_outbox WHERE ref_id=$1)").bind(invoice).fetch_one(pool).await?;
        anyhow::ensure!(counts == (1, 1, 1), "unexpected order/outbox counts: {counts:?}");
        let fresh = submit_with_key(&Uuid::new_v4().to_string(), "fixture-target").await;
        anyhow::ensure!(fresh.status() == StatusCode::CREATED, "new checkout after repricing failed: {}", fresh.status());
        let fresh: serde_json::Value = serde_json::from_slice(&axum::body::to_bytes(fresh.into_body(), 65536).await?)?;
        let fresh_invoice = fresh["transaction"]["invoiceNumber"].as_str().ok_or_else(|| anyhow::anyhow!("new invoice missing"))?;
        anyhow::ensure!(fresh_invoice != invoice, "new checkout reused the original invoice");
        anyhow::ensure!(fresh["paymentInfo"]["totalAmount"] == 16500, "new checkout did not use the updated price");

        sqlx::query("UPDATE payment_methods SET status='inactive' WHERE id=$1")
            .bind(method).execute(pool).await?;
        let blocked = submit_with_key(&Uuid::new_v4().to_string(), "fixture-target").await;
        anyhow::ensure!(blocked.status() == StatusCode::BAD_REQUEST, "inactive payment method accepted a new checkout");
        let replay = submit("fixture-target").await;
        anyhow::ensure!(replay.status() == StatusCode::CREATED, "inactive method prevented recovery of an existing invoice");
        let recovered: serde_json::Value = serde_json::from_slice(&axum::body::to_bytes(replay.into_body(), 65536).await?)?;
        anyhow::ensure!(recovered == body, "inactive method changed the recovered invoice");
        let totals: (i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM guest_transactions), (SELECT count(*) FROM provider_outbox)")
            .fetch_one(pool).await?;
        anyhow::ensure!(totals == (2, 2), "rejected checkout or replay created extra records: {totals:?}");

        sqlx::query("UPDATE payment_methods SET status='active', admin_fee=2500 WHERE id=$1")
            .bind(method).execute(pool).await?;

        let original = check_public(State(fixture.app_state()), Json(CheckGuestTransactionPayload {
            invoice_number: invoice.into(), whatsapp: "081234567890".into(),
        })).await;
        anyhow::ensure!(original.status() == StatusCode::OK, "original invoice lookup failed after price and fee changes");
        let original: serde_json::Value = serde_json::from_slice(&axum::body::to_bytes(original.into_body(), 65536).await?)?;
        anyhow::ensure!(original["invoiceNumber"] == invoice && original["amount"] == 12000
            && original["adminFee"] == 1500 && original["totalAmount"] == 13500,
            "lookup used current prices or fees instead of the original invoice amounts");
        let repriced_key = Uuid::new_v4().to_string();
        let repriced = submit_with_key(&repriced_key, "fixture-target").await;
        anyhow::ensure!(repriced.status() == StatusCode::CREATED, "new checkout failed after changing the admin fee");
        let repriced: serde_json::Value = serde_json::from_slice(&axum::body::to_bytes(repriced.into_body(), 65536).await?)?;
        anyhow::ensure!(repriced["paymentInfo"]["amount"] == 15000
            && repriced["paymentInfo"]["adminFee"] == 2500
            && repriced["paymentInfo"]["totalAmount"] == 17500,
            "new checkout did not use the updated fee and price");
        let repriced_invoice = repriced["transaction"]["invoiceNumber"].as_str()
            .ok_or_else(|| anyhow::anyhow!("repriced invoice missing"))?;
        let saved = check_public(State(fixture.app_state()), Json(CheckGuestTransactionPayload {
            invoice_number: repriced_invoice.into(), whatsapp: "081234567890".into(),
        })).await;
        anyhow::ensure!(saved.status() == StatusCode::OK, "repriced invoice could not be retrieved");
        let saved: serde_json::Value = serde_json::from_slice(&axum::body::to_bytes(saved.into_body(), 65536).await?)?;
        anyhow::ensure!(saved["invoiceNumber"] == repriced_invoice && saved["amount"] == 15000
            && saved["adminFee"] == 2500 && saved["totalAmount"] == 17500
            && saved["paymentStatus"] == "waiting_payment", "saved repriced invoice does not match checkout");
        let repriced_replay = submit_with_key(&repriced_key, "fixture-target").await;
        anyhow::ensure!(repriced_replay.status() == StatusCode::CREATED, "repriced invoice replay failed");
        let repriced_replay: serde_json::Value = serde_json::from_slice(
            &axum::body::to_bytes(repriced_replay.into_body(), 65536).await?,
        )?;
        anyhow::ensure!(repriced_replay == repriced, "replay changed the repriced invoice");

        let persisted: (i64, i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM guest_transactions),
                    (SELECT count(*) FROM provider_outbox),
                    (SELECT count(*) FROM provider_outbox WHERE ref_id=$1 AND state='pending'),
                    (SELECT count(*) FROM guest_transaction_status_events e
                     JOIN guest_transactions g ON g.id=e.transaction_id
                     WHERE g.invoice_number=$1 AND e.status='pending')",
        ).bind(repriced_invoice).fetch_one(pool).await?;
        anyhow::ensure!(persisted == (3, 3, 1, 1), "new invoice must have exactly one pending event and provider job: {persisted:?}");

        let job: serde_json::Value = sqlx::query_scalar(
            "SELECT payload FROM provider_outbox WHERE ref_id=$1",
        ).bind(repriced_invoice).fetch_one(pool).await?;
        anyhow::ensure!(job["invoiceNumber"] == repriced_invoice
            && job["productCode"] == "CHECKOUT-TEST"
            && job["target"] == "fixture-target"
            && job["amount"] == 15000,
            "provider job must identify the order and use the product amount without the payment fee");

        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn guest_checkout_json_enforces_inclusive_payment_limits() -> anyhow::Result<()> {
    with_guest_checkout_fixture(async |fixture, method| {
        let pool = &fixture.pool;
        sqlx::query("UPDATE products SET price_basic=15000 WHERE code='CHECKOUT-TEST'")
            .execute(pool).await?;
        let submit_with_key = |key: &str, target: &str| {
            submit_guest_checkout_fixture(fixture, method, key, target.into(), None, None)
        };
        let before = checkout_record_totals(pool).await?;
        let expected = (before.0 + 1, before.1 + 1, before.2 + 1, before.3 + 1);
        sqlx::query("UPDATE payment_methods SET min_amount=16501 WHERE id=$1")
            .bind(method).execute(pool).await?;
        let below_minimum = submit_with_key(&Uuid::new_v4().to_string(), "fixture-target").await;
        anyhow::ensure!(below_minimum.status() == StatusCode::BAD_REQUEST, "checkout accepted a total below the payment minimum");
        let rejection: serde_json::Value = serde_json::from_slice(&axum::body::to_bytes(below_minimum.into_body(), 4096).await?)?;
        anyhow::ensure!(rejection["message"] == "Minimum amount is Rp 16501", "checkout rejected for an unexpected reason");

        sqlx::query("UPDATE payment_methods SET min_amount=10000, max_amount=16499 WHERE id=$1")
            .bind(method).execute(pool).await?;
        let boundary_key = Uuid::new_v4().to_string();
        let above_maximum = submit_with_key(&boundary_key, "fixture-target").await;
        anyhow::ensure!(above_maximum.status() == StatusCode::BAD_REQUEST, "checkout accepted a total above the payment maximum");
        let rejection: serde_json::Value = serde_json::from_slice(&axum::body::to_bytes(above_maximum.into_body(), 4096).await?)?;
        anyhow::ensure!(rejection["message"] == "Maximum amount is Rp 16499", "checkout rejected for an unexpected reason");

        anyhow::ensure!(checkout_record_totals(pool).await? == before,
            "out-of-bounds payment attempts changed checkout records");
        sqlx::query("UPDATE payment_methods SET status='active', min_amount=16500, max_amount=16500 WHERE id=$1")
            .bind(method).execute(pool).await?;
        let at_limit = submit_with_key(&boundary_key, "fixture-target").await;
        anyhow::ensure!(at_limit.status() == StatusCode::CREATED, "exact payment limit rejected: {}", at_limit.status());
        let at_limit: serde_json::Value = serde_json::from_slice(&axum::body::to_bytes(at_limit.into_body(), 65536).await?)?;
        anyhow::ensure!(at_limit["paymentInfo"]["totalAmount"] == 16500);
        let limit_replay = submit_with_key(&boundary_key, "fixture-target").await;
        anyhow::ensure!(limit_replay.status() == StatusCode::CREATED, "boundary checkout replay failed");
        let limit_replay: serde_json::Value = serde_json::from_slice(&axum::body::to_bytes(limit_replay.into_body(), 65536).await?)?;
        anyhow::ensure!(limit_replay == at_limit, "boundary checkout replay changed the invoice or total");
        let limit_invoice = at_limit["transaction"]["invoiceNumber"].as_str()
            .ok_or_else(|| anyhow::anyhow!("boundary invoice missing"))?;
        let lookup = |whatsapp: &str| check_public(State(fixture.app_state()), Json(CheckGuestTransactionPayload {
            invoice_number: limit_invoice.into(), whatsapp: whatsapp.into(),
        }));
        let denied = lookup("080000000000").await;
        anyhow::ensure!(denied.status() == StatusCode::NOT_FOUND, "mismatched WhatsApp could look up the invoice");
        let missing = check_public(State(fixture.app_state()), Json(CheckGuestTransactionPayload {
            invoice_number: "NONEXISTENT-FIXTURE-INVOICE".into(),
            whatsapp: "081234567890".into(),
        })).await;
        anyhow::ensure!(missing.status() == denied.status(), "unmatched contact and missing invoice returned different statuses");
        let denied_body = axum::body::to_bytes(denied.into_body(), 4096).await?;
        let missing_body = axum::body::to_bytes(missing.into_body(), 4096).await?;
        anyhow::ensure!(denied_body == missing_body, "lookup response disclosed whether an invoice exists");
        let found = lookup("0812 3456 7890").await;
        anyhow::ensure!(found.status() == StatusCode::OK, "checkout invoice lookup failed");
        let found: serde_json::Value = serde_json::from_slice(&axum::body::to_bytes(found.into_body(), 65536).await?)?;
        anyhow::ensure!(found["invoiceNumber"] == limit_invoice && found["totalAmount"] == 16500 && found["paymentStatus"] == "waiting_payment", "lookup did not match the saved checkout");
        anyhow::ensure!(checkout_record_totals(pool).await? == expected,
            "boundary confirmation, replay, or lookup changed checkout records unexpectedly");
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn guest_checkout_json_recovers_after_write_failures() -> anyhow::Result<()> {
    with_guest_checkout_fixture(async |fixture, method| {
        let pool = &fixture.pool;
        sqlx::query("UPDATE products SET price_basic=15000 WHERE code='CHECKOUT-TEST'")
            .execute(pool).await?;
        sqlx::query("UPDATE payment_methods SET admin_fee=2500, min_amount=16500, max_amount=17500 WHERE id=$1")
            .bind(method).execute(pool).await?;
        let submit_with_key = |key: &str, target: &str| {
            submit_guest_checkout_fixture(fixture, method, key, target.into(), None, None)
        };
        let rollback_counts = || checkout_record_totals(pool);
        let before_failure = rollback_counts().await?;
        sqlx::query("ALTER TABLE provider_outbox ADD CONSTRAINT fixture_reject_outbox CHECK (false) NOT VALID")
            .execute(pool).await?;
        let retry_key = Uuid::new_v4().to_string();
        let failed = submit_with_key(&retry_key, "fixture-rollback-target").await;
        anyhow::ensure!(failed.status() == StatusCode::INTERNAL_SERVER_ERROR, "checkout succeeded without a provider job");
        let after_failure = rollback_counts().await?;
        anyhow::ensure!(after_failure == before_failure, "failed checkout left partial records: {before_failure:?} → {after_failure:?}");
        sqlx::query("ALTER TABLE provider_outbox DROP CONSTRAINT fixture_reject_outbox")
            .execute(pool).await?;
        let retried = submit_with_key(&retry_key, "fixture-rollback-target").await;
        anyhow::ensure!(retried.status() == StatusCode::CREATED, "retry after rollback failed: {}", retried.status());
        let recovered: GuestCreateResponse = serde_json::from_slice(
            &axum::body::to_bytes(retried.into_body(), 65536).await?,
        )?;
        let recovery_replay = submit_with_key(&retry_key, "fixture-rollback-target").await;
        anyhow::ensure!(recovery_replay.status() == StatusCode::CREATED, "replay after recovery failed");
        let recovery_replay: GuestCreateResponse = serde_json::from_slice(
            &axum::body::to_bytes(recovery_replay.into_body(), 65536).await?,
        )?;
        anyhow::ensure!(recovery_replay.transaction.invoice_number == recovered.transaction.invoice_number
            && recovery_replay.payment_info.total_amount == recovered.payment_info.total_amount,
            "replay after recovery changed the invoice or total");
        let (orders, jobs, events, keys) = before_failure;
        anyhow::ensure!(rollback_counts().await? == (orders + 1, jobs + 1, events + 1, keys + 1),
            "recovery and replay must persist exactly one record in each checkout table");
        let recovered_counts: (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM guest_transactions WHERE target='fixture-rollback-target'),
                    (SELECT count(*) FROM provider_outbox WHERE ref_id=$1 AND state='pending'),
                    (SELECT count(*) FROM guest_transaction_status_events e JOIN guest_transactions g
                     ON g.id=e.transaction_id WHERE g.invoice_number=$1 AND e.status='pending')",
        ).bind(&recovered.transaction.invoice_number).fetch_one(pool).await?;
        anyhow::ensure!(recovered_counts == (1, 1, 1), "retry did not persist exactly one order, provider job, and initial event: {recovered_counts:?}");
        let stored_retry_key = digest_guest_idempotency_key(
            fixture.app_state().session_token_hash_secret.as_bytes(), &retry_key,
        );
        let completed_invoice: Option<String> = sqlx::query_scalar(
            "SELECT g.invoice_number FROM guest_checkout_idempotency i
             JOIN guest_transactions g ON g.id=i.transaction_id
             WHERE i.idempotency_key=$1 AND i.state='completed' AND i.response_status=201",
        ).bind(stored_retry_key).fetch_optional(pool).await?;
        anyhow::ensure!(completed_invoice.as_deref() == Some(recovered.transaction.invoice_number.as_str()),
            "recovered checkout did not complete the original key against the recovered invoice");
        let recovered_lookup = check_public(State(fixture.app_state()), Json(CheckGuestTransactionPayload {
            invoice_number: recovered.transaction.invoice_number.clone(),
            whatsapp: "081234567890".into(),
        })).await;
        anyhow::ensure!(recovered_lookup.status() == StatusCode::OK, "recovered invoice was not available for lookup");
        let recovered_lookup: serde_json::Value = serde_json::from_slice(
            &axum::body::to_bytes(recovered_lookup.into_body(), 65536).await?,
        )?;
        anyhow::ensure!(recovered_lookup["invoiceNumber"] == recovered.transaction.invoice_number
            && recovered_lookup["target"] == "fixture-rollback-target"
            && recovered_lookup["totalAmount"] == 17500
            && recovered_lookup["paymentStatus"] == "waiting_payment",
            "lookup did not match the checkout recovered after rollback");

        // Reject finalization after the order, status event, and outbox have been inserted.
        let before_finalize_failure = rollback_counts().await?;
        sqlx::query("ALTER TABLE guest_checkout_idempotency ADD CONSTRAINT fixture_reject_completion CHECK (state <> 'completed') NOT VALID")
            .execute(pool).await?;
        let finalize_key = Uuid::new_v4().to_string();
        let failed = submit_with_key(&finalize_key, "fixture-finalize-target").await;
        anyhow::ensure!(failed.status() == StatusCode::INTERNAL_SERVER_ERROR, "checkout accepted failed idempotency finalization");
        anyhow::ensure!(rollback_counts().await? == before_finalize_failure, "finalization failure left partial checkout records");
        sqlx::query("ALTER TABLE guest_checkout_idempotency DROP CONSTRAINT fixture_reject_completion")
            .execute(pool).await?;
        let retry = submit_with_key(&finalize_key, "fixture-finalize-target").await;
        anyhow::ensure!(retry.status() == StatusCode::CREATED, "retry after finalization failure returned {}", retry.status());
        let (orders, jobs, events, keys) = before_finalize_failure;
        anyhow::ensure!(rollback_counts().await? == (orders + 1, jobs + 1, events + 1, keys + 1),
            "retry after finalization failure did not persist exactly one record per checkout table");
        Ok(())
    }).await
}

#[tokio::test]
async fn checkout_in_progress_keeps_the_original_submission() -> anyhow::Result<()> {
    let form = CheckoutPreviewForm {
        key: Uuid::nil(),
        target: "fixture-target".into(),
        whatsapp: "081234567890".into(),
        voucher_code: String::new(),
        action: CheckoutPreviewAction::Confirm,
    };
    let quoted = CheckoutQuote {
        product_price: CHECKOUT_FIXTURE_PRICE,
        admin_fee: CHECKOUT_FIXTURE_ADMIN_FEE,
        discount_amount: None,
        voucher_code: None,
        unique_code: false,
        flash_sale: false,
        total: CHECKOUT_FIXTURE_PRICE + CHECKOUT_FIXTURE_ADMIN_FEE,
    };
    let response = checkout_failure_form(
        crate::services::idempotency::in_progress_response(),
        &form,
        &quoted,
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    let html = String::from_utf8(
        axum::body::to_bytes(response.into_body(), 8192)
            .await?
            .to_vec(),
    )?;
    assert!(html.contains("Pesanan sedang diproses"));
    assert!(html.contains("kirim ulang tanpa mengubah isian"));
    assert!(html.contains(&format!("name='key' value='{}'", form.key)));
    assert!(html.contains("name='target' value='fixture-target'"));
    assert!(html.contains("name='whatsapp' type='tel' value='081234567890'"));
    Ok(())
}

async fn with_checkout_preview(
    scenario: impl for<'a> std::ops::AsyncFnOnce(
        &'a Fixture,
        Uuid,
        std::net::SocketAddr,
        reqwest::Client,
    ) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    with_guest_checkout_fixture(async |fixture, method| {
        sqlx::query("INSERT INTO site_settings(key,value) VALUES('invoicePrefix',to_jsonb($1::text)) ON CONFLICT(key) DO UPDATE SET value=excluded.value")
            .bind("UJI+&#'").execute(&fixture.pool).await?;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let client = reqwest::Client::builder().no_proxy()
            .timeout(std::time::Duration::from_secs(10)).build()?;
        let app = checkout_preview_router(fixture.app_state(), method);
        let (stop, shutdown) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).with_graceful_shutdown(async { let _ = shutdown.await; }).await
        });
        let result = scenario(fixture, method, address, client).await;
        let _ = stop.send(());
        server.await??;
        result
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_creates_order_only_on_confirmation() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, _, address, client| {
            let url = format!("http://{address}/checkout");
            let key = Uuid::new_v4().to_string();
            let submit_with_key = |key: &str, action: &str, target: &str, whatsapp: &str|
                checkout_preview_form(&client, &url, key, target, whatsapp, "", action).send();
            let submit = |action: &str, target: &str, whatsapp: &str| submit_with_key(&key, action, target, whatsapp);
            let counts = || sqlx::query_as::<_, (i64, i64)>(
                "SELECT (SELECT count(*) FROM guest_transactions), (SELECT count(*) FROM provider_outbox)",
            ).fetch_one(&fixture.pool);
            let phone = "081234567890";
            for action in ["review", "confirm"] {
                let invalid = submit(action, "fixture-original", "123").await?;
                anyhow::ensure!(invalid.status() == StatusCode::BAD_REQUEST, "{action} accepted an invalid WhatsApp number");
                let html = invalid.text().await?;
                anyhow::ensure!(html.contains("Masukkan nomor WhatsApp uji dengan 8–20 digit.")
                    && html.contains("name='target' value='fixture-original'"),
                    "{action} did not offer correction while retaining the target");
                anyhow::ensure!(counts().await? == (0, 0), "invalid {action} created an order or provider job");
            }
            for (action, heading) in [("review", "Tinjau pesanan uji</h2>"), ("edit", "Ringkasan pesanan uji</h2>")] {
                let response = submit(action, "fixture-original", phone).await?;
                anyhow::ensure!(response.status() == StatusCode::OK, "{action} failed: {}", response.status());
                anyhow::ensure!(response.text().await?.contains(heading), "{action} returned the wrong page");
                anyhow::ensure!(counts().await? == (0, 0), "{action} created an order or provider job");
            }
            let review = submit("review", "fixture-corrected", phone).await?;
            anyhow::ensure!(review.status() == StatusCode::OK, "corrected target could not be reviewed");
            let review = review.text().await?;
            anyhow::ensure!(review.contains("<dd>fixture-corrected</dd>") && !review.contains("fixture-original"),
                "review did not show the corrected target");
            anyhow::ensure!(counts().await? == (0, 0), "reviewing the correction created an order or provider job");
            let response = submit("confirm", "fixture-corrected", phone).await?;
            anyhow::ensure!(response.status() == StatusCode::CREATED, "confirmation failed: {}", response.status());
            let receipt = response.text().await?;
            let invoice: String = sqlx::query_scalar(
                "SELECT invoice_number FROM guest_transactions WHERE target='fixture-corrected' AND total_amount=13500",
            ).fetch_one(&fixture.pool).await?;
            let suffix = invoice.strip_prefix("UJI+&#'")
                .ok_or_else(|| anyhow::anyhow!("checkout did not use the fixture invoice prefix"))?;
            let visible_invoice = format!("UJI+&amp;#&#39;{suffix}");
            anyhow::ensure!(receipt.contains(&format!("<dt>Invoice uji</dt><dd>{visible_invoice}</dd>")),
                "receipt did not display the stored invoice");
            let conflict = submit("confirm", "fixture-original", phone).await?;
            anyhow::ensure!(conflict.status() == StatusCode::CONFLICT, "changed confirmation reused a completed checkout key");
            let conflict_html = conflict.text().await?;
            anyhow::ensure!(conflict_html.contains("Isian berbeda dari pengiriman sebelumnya.")
                && !conflict_html.contains(suffix), "conflicting confirmation did not show the correction message or exposed the invoice");
            anyhow::ensure!(counts().await? == (1, 1), "conflicting confirmation created an order or provider job");
            let replay = submit("confirm", "fixture-corrected", phone).await?;
            anyhow::ensure!(replay.status() == StatusCode::CREATED, "confirmation replay failed: {}", replay.status());
            anyhow::ensure!(replay.text().await?.contains(&visible_invoice), "replay did not show the original invoice");
            anyhow::ensure!(counts().await? == (1, 1), "confirmation and replay must persist one order and one provider job");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_tracks_invoice_status_and_replaces_expired_order(
) -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, _, address, client| {
            let url = format!("http://{address}/checkout");
            let key = Uuid::new_v4().to_string();
            let phone = "081234567890";
            let counts = || checkout_record_totals(&fixture.pool);
            let (orders, jobs, events, keys) = counts().await?;
            let after_confirmation = (orders + 1, jobs + 1, events + 1, keys + 1);
            let response = checkout_preview_form(&client, &url, &key, "fixture-corrected", phone, "", "confirm").send().await?;
            anyhow::ensure!(response.status() == StatusCode::CREATED, "invoice setup confirmation failed: {}", response.status());
            let receipt = response.text().await?;
            let invoice: String = sqlx::query_scalar(
                "SELECT invoice_number FROM guest_transactions WHERE target='fixture-corrected' AND total_amount=13500",
            ).fetch_one(&fixture.pool).await?;
            let suffix = invoice.strip_prefix("UJI+&#'")
                .ok_or_else(|| anyhow::anyhow!("checkout did not use the fixture invoice prefix"))?;
            let visible_invoice = html_escape(&invoice);
            let expected_href = format!("/check-transaction?invoice=UJI%2B%26%23%27{suffix}");
            anyhow::ensure!(counts().await? == after_confirmation, "invoice setup did not create exactly one checkout record of each kind");
            let follow_lookup_link = |html: &str, label: &str| -> anyhow::Result<_> {
                let href = html.split("<a href='").skip(1)
                    .filter_map(|part| part.split_once("'>"))
                    .find_map(|(href, text)| text.strip_prefix(label).and_then(|tail| tail.starts_with("</a>").then_some(href)))
                    .ok_or_else(|| anyhow::anyhow!("missing lookup link: {label}"))?;
                anyhow::ensure!(href == expected_href, "{label} did not encode the full invoice as one query value");
                Ok(client.get(format!("http://{address}{href}")).send())
            };
            let prefilled = follow_lookup_link(&receipt, "Cek status invoice uji")?.await?;
            anyhow::ensure!(prefilled.status() == StatusCode::OK
                && prefilled.text().await?.contains(&format!("name='invoiceNumber' value='{visible_invoice}'")),
                "lookup form did not retain the complete invoice from confirmation");
            let lookup_url = format!("http://{address}/check-transaction");
            let lookup = |whatsapp: &str| client.post(&lookup_url)
                .header("host", "127.0.0.1:19012")
                .header("origin", "http://127.0.0.1:19012")
                .header("referer", "http://127.0.0.1:19012/check-transaction")
                .form(&[("invoiceNumber", invoice.as_str()), ("whatsapp", whatsapp)]).send();
            let denied = lookup("080000000000").await?;
            anyhow::ensure!(denied.status() == StatusCode::NOT_FOUND, "wrong WhatsApp must not open the invoice");
            let denied_html = denied.text().await?;
            anyhow::ensure!(denied_html.contains("Invoice atau nomor WhatsApp tidak cocok.")
                && !denied_html.contains("Rp13.500"), "wrong WhatsApp response disclosed checkout details");
            let found = lookup("0812 3456 7890").await?;
            anyhow::ensure!(found.status() == StatusCode::OK, "invoice lookup failed: {}", found.status());
            let found_html = found.text().await?;
            let expiry_guidance = "Batas pembayaran invoice ini sudah lewat.";
            anyhow::ensure!(!found_html.contains(expiry_guidance), "waiting invoice showed expiry guidance");
            anyhow::ensure!(found_html.contains(&format!("<dt>Invoice uji</dt><dd>{visible_invoice}</dd>"))
                && found_html.contains("<dt>Total</dt><dd><strong>Rp13.500</strong></dd>")
                && found_html.contains("<dt>Status pembayaran</dt><dd>Menunggu pembayaran</dd>"),
                "invoice lookup did not show the stored receipt and payment status");
            let prefilled = follow_lookup_link(&found_html, "Cek ulang invoice ini")?.await?;
            anyhow::ensure!(prefilled.status() == StatusCode::OK
                && prefilled.text().await?.contains(&format!("name='invoiceNumber' value='{visible_invoice}'")),
                "recheck form did not retain the complete invoice");
            sqlx::query("UPDATE guest_transactions SET payment_status='paid', transaction_status='processing', paid_at=now() WHERE invoice_number=$1")
                .bind(&invoice).execute(&fixture.pool).await?;
            let refreshed = lookup(phone).await?;
            anyhow::ensure!(refreshed.status() == StatusCode::OK, "updated invoice lookup failed: {}", refreshed.status());
            let refreshed_html = refreshed.text().await?;
            anyhow::ensure!(refreshed_html.contains(&format!("<dt>Invoice uji</dt><dd>{visible_invoice}</dd>"))
                && refreshed_html.contains("<dt>Total</dt><dd><strong>Rp13.500</strong></dd>")
                && refreshed_html.contains("<dt>Status pembayaran</dt><dd>Sudah dibayar</dd>")
                && refreshed_html.contains("<dt>Status pesanan</dt><dd>Sedang diproses</dd>"),
                "lookup did not show the updated payment and order statuses for the original invoice");
            anyhow::ensure!(!refreshed_html.contains(expiry_guidance), "paid invoice showed expiry guidance");
            sqlx::query("UPDATE guest_transactions SET payment_status='cancelled', transaction_status='cancelled', paid_at=NULL WHERE invoice_number=$1")
                .bind(&invoice).execute(&fixture.pool).await?;
            let cancelled = lookup(phone).await?;
            anyhow::ensure!(cancelled.status() == StatusCode::OK, "cancelled invoice is no longer readable");
            let cancelled_html = cancelled.text().await?;
            anyhow::ensure!(cancelled_html.contains("<dt>Status pembayaran</dt><dd>Dibatalkan</dd>")
                && cancelled_html.contains("<dt>Status pesanan</dt><dd>Dibatalkan</dd>"),
                "cancelled invoice did not show both cancellation statuses");
            anyhow::ensure!(!cancelled_html.contains(expiry_guidance), "cancelled invoice showed expiry guidance");

            sqlx::query("UPDATE guest_transactions SET payment_status='expired', transaction_status='pending', expired_at='2025-01-01 20:15:00+00' WHERE invoice_number=$1")
                .bind(&invoice).execute(&fixture.pool).await?;
            let expired = lookup(phone).await?;
            anyhow::ensure!(expired.status() == StatusCode::OK, "expired invoice is no longer readable");
            let expired_html = expired.text().await?;
            anyhow::ensure!(expired_html.contains(&format!("<dt>Invoice uji</dt><dd>{visible_invoice}</dd>"))
                && expired_html.contains("<dt>Status pembayaran</dt><dd>Kedaluwarsa</dd>")
                && expired_html.contains("<dt>Status pesanan</dt><dd>Menunggu proses</dd>")
                && expired_html.contains("02/01/2025 03:15 WIB</time>"),
                "expired invoice did not show its saved status and deadline");
            anyhow::ensure!(expired_html.contains(expiry_guidance)
                && expired_html.contains("href='/checkout'>Buat pesanan uji baru</a>"),
                "expired invoice did not explain how to start a new checkout");
            anyhow::ensure!(counts().await? == after_confirmation, "invoice lookup changed checkout records");

            let fresh_form = client.get(&url).send().await?.error_for_status()?.text().await?;
            let fresh_key = fresh_form.split_once("name='key' value='")
                .and_then(|(_, tail)| tail.split_once('\''))
                .map(|(value, _)| value)
                .ok_or_else(|| anyhow::anyhow!("new checkout form did not issue a key"))?;
            anyhow::ensure!(fresh_key != key && counts().await? == after_confirmation,
                "opening checkout must issue a new key without creating an order");
            for (action, status) in [("review", StatusCode::OK), ("confirm", StatusCode::CREATED)] {
                let response = checkout_preview_form(&client, &url, fresh_key, "fixture-corrected", phone, "", action).send().await?;
                anyhow::ensure!(response.status() == status, "replacement checkout {action} returned {}", response.status());
                if action == "review" {
                    anyhow::ensure!(counts().await? == after_confirmation, "replacement review changed checkout records");
                }
            }
            let invoices: Vec<(String, String)> = sqlx::query_as(
                "SELECT invoice_number,payment_status FROM guest_transactions WHERE target='fixture-corrected' ORDER BY payment_status",
            ).fetch_all(&fixture.pool).await?;
            anyhow::ensure!(matches!(invoices.as_slice(), [(old, expired), (new, waiting)]
                if old == &invoice && expired == "expired" && new != old && waiting == "waiting_payment"),
                "replacement checkout did not preserve the expired invoice and create a distinct waiting invoice");
            anyhow::ensure!(counts().await? == (orders + 2, jobs + 2, events + 2, keys + 2),
                "replacement confirmation did not add exactly one checkout record of each kind");
            Ok(())
    }).await
}

async fn with_guest_checkout_fixture(
    scenario: impl for<'a> std::ops::AsyncFnOnce(&'a Fixture, Uuid) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let fixture = Fixture::create(
        &std::env::var("CHECKOUT_FIXTURE_POSTGRES")?,
        &std::env::var("CHECKOUT_FIXTURE_REDIS")?,
    )
    .await?;
    let result = async {
        let method = seed_checkout_fixture(&fixture.pool).await?;
        scenario(&fixture, method).await
    }
    .await;
    result.and(fixture.cleanup().await)
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_fixture_applies_guest_refund_proof_schema() -> anyhow::Result<()> {
    with_guest_checkout_fixture(async |fixture, _| {
        let table: Option<String> =
            sqlx::query_scalar("SELECT to_regclass('guest_refund_transfer_proofs')::TEXT")
                .fetch_one(&fixture.pool)
                .await?;
        anyhow::ensure!(
            table.as_deref() == Some("guest_refund_transfer_proofs"),
            "checkout fixture is missing the refund-proof persistence table"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn guest_checkout_json_uses_regular_price_after_flash_sellout() -> anyhow::Result<()> {
    with_guest_checkout_fixture(async |fixture, method| {
            let flash_sale_id = seed_single_unit_flash(&fixture.pool).await?;
            let (orders, jobs, events, keys) = checkout_record_totals(&fixture.pool).await?;
            let flash = submit_flash_checkout(fixture, method, Uuid::new_v4().to_string(), "fixture-flash".into()).await?;
            anyhow::ensure!(flash.0 == StatusCode::CREATED, "flash checkout failed: {}", flash.0);
            let flash: GuestCreateResponse = serde_json::from_slice(&flash.1)?;
            anyhow::ensure!(flash.payment_info.amount == 10_000 && flash.payment_info.total_amount == 11_500,
                "flash checkout did not apply the discounted price: amount {} total {}", flash.payment_info.amount, flash.payment_info.total_amount);
            let sold: i64 = sqlx::query_scalar("SELECT sold_count FROM content_flash_products WHERE flash_sale_id=$1")
                .bind(flash_sale_id).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(sold == 1, "flash checkout did not consume the single-item stock");
            let regular = submit_flash_checkout(fixture, method, Uuid::new_v4().to_string(), "fixture-after-flash".into()).await?;
            anyhow::ensure!(regular.0 == StatusCode::CREATED, "post-flash checkout failed: {}", regular.0);
            let regular: GuestCreateResponse = serde_json::from_slice(&regular.1)?;
            anyhow::ensure!(regular.payment_info.amount == 12_000 && regular.payment_info.total_amount == 13_500,
                "checkout after sold-out flash sale did not return to the base price: amount {} total {}", regular.payment_info.amount, regular.payment_info.total_amount);
            let flash_snapshot: Option<String> = sqlx::query_scalar(
                "SELECT snapshot->>'flashSaleId' FROM guest_transactions WHERE target='fixture-flash'",
            ).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(flash_snapshot.as_deref() == Some(flash_sale_id.to_string().as_str()),
                "flash checkout did not record its flash sale reservation");
            let regular_snapshot: Option<String> = sqlx::query_scalar(
                "SELECT snapshot->>'flashSaleId' FROM guest_transactions WHERE target='fixture-after-flash'",
            ).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(regular_snapshot.is_none(), "sold-out flash sale leaked into a normal checkout snapshot");
            anyhow::ensure!(checkout_record_totals(&fixture.pool).await? == (orders + 2, jobs + 2, events + 2, keys + 2),
                "flash and regular checkouts must each add one order, outbox job, status event, and idempotency record");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn guest_checkout_json_consumes_single_use_voucher_once() -> anyhow::Result<()> {
    with_guest_checkout_fixture(async |fixture, method| {
            let submit_voucher = async |key: &str, target: &str| {
                let response = submit_guest_checkout_fixture(
                    fixture, method, key, target.into(), Some(false), Some("FIXTURE3K"),
                ).await;
                anyhow::Ok((response.status(), axum::body::to_bytes(response.into_body(), 65536).await?))
            };
            sqlx::query("INSERT INTO vouchers(code,kind,discount_type,discount_value,max_uses,min_purchase) VALUES('FIXTURE3K','discount','fixed',3000,1,0)")
                .execute(&fixture.pool).await?;
            let (orders, jobs, events, keys) = checkout_record_totals(&fixture.pool).await?;
            let expected = (orders + 1, jobs + 1, events + 1, keys + 1);
            let voucher_key = Uuid::new_v4().to_string();
            let voucher = submit_voucher(&voucher_key, "fixture-voucher").await?;
            anyhow::ensure!(voucher.0 == StatusCode::CREATED, "voucher checkout failed: {}", voucher.0);
            let voucher: GuestCreateResponse = serde_json::from_slice(&voucher.1)?;
            anyhow::ensure!(voucher.payment_info.amount == 9_000 && voucher.payment_info.total_amount == 10_500,
                "voucher checkout did not apply the fixed discount: amount {} total {}", voucher.payment_info.amount, voucher.payment_info.total_amount);
            let voucher_state: (i64, bool) = sqlx::query_as("SELECT used_count,is_redeemed FROM vouchers WHERE code='FIXTURE3K'")
                .fetch_one(&fixture.pool).await?;
            anyhow::ensure!(voucher_state == (1, true), "voucher checkout did not consume the single-use quota: {voucher_state:?}");
            let voucher_snapshot: Option<String> = sqlx::query_scalar(
                "SELECT snapshot->>'discountVoucherCode' FROM guest_transactions WHERE target='fixture-voucher'",
            ).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(voucher_snapshot.as_deref() == Some("FIXTURE3K"), "voucher checkout did not record the applied code");
            anyhow::ensure!(checkout_record_totals(&fixture.pool).await? == expected,
                "voucher checkout did not create one order, outbox job, status event, and idempotency record");
            let replay = submit_voucher(&voucher_key, "fixture-voucher").await?;
            anyhow::ensure!(replay.0 == StatusCode::CREATED, "voucher checkout replay failed: {}", replay.0);
            let replay: GuestCreateResponse = serde_json::from_slice(&replay.1)?;
            anyhow::ensure!(replay.payment_info.amount == 9_000, "voucher replay changed the discounted amount");
            let reuse = submit_voucher(&Uuid::new_v4().to_string(), "fixture-voucher-reuse").await?;
            anyhow::ensure!(reuse.0 == StatusCode::BAD_REQUEST, "exhausted voucher checkout returned {}", reuse.0);
            anyhow::ensure!(reuse.1.windows("Kuota voucher diskon sudah habis".len()).any(|w| w == "Kuota voucher diskon sudah habis".as_bytes()), "exhausted voucher rejection did not explain the quota");
            anyhow::ensure!(checkout_record_totals(&fixture.pool).await? == expected,
                "voucher replay and rejection changed checkout records");
            let discount: Option<i64> = sqlx::query_scalar("SELECT discount_amount FROM guest_transactions WHERE target='fixture-voucher'")
                .fetch_one(&fixture.pool).await?;
            anyhow::ensure!(discount == Some(3_000), "voucher order did not store the discount amount");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_replays_concurrent_confirmations_without_discounts(
) -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, _, address, client| {
            let url = format!("http://{address}/checkout");
            let key = Uuid::new_v4().to_string();
            let (orders, jobs, events, keys) = checkout_record_totals(&fixture.pool).await?;
            let confirm = || checkout_preview_form(&client, &url, &key, "fixture-concurrent", "081234567890", "", "confirm").send();
            let left = confirm();
            let right = confirm();
            let (left, right) = tokio::join!(left, right);
            let left = left?;
            let right = right?;
            anyhow::ensure!(left.status() == StatusCode::CREATED && right.status() == StatusCode::CREATED,
                "concurrent form confirmations returned {} and {}", left.status(), right.status());
            let (left, right) = tokio::join!(left.text(), right.text());
            let left = left?;
            let right = right?;
            let concurrent_invoice: String = sqlx::query_scalar(
                "SELECT invoice_number FROM guest_transactions WHERE target='fixture-concurrent'",
            ).fetch_one(&fixture.pool).await?;
            let concurrent_invoice_html = html_escape(&concurrent_invoice);
            anyhow::ensure!(left == right && left.contains(&format!("<dt>Invoice uji</dt><dd>{concurrent_invoice_html}</dd>")),
                "concurrent confirmations did not return the same stored invoice");
            anyhow::ensure!(checkout_record_totals(&fixture.pool).await? == (orders + 1, jobs + 1, events + 1, keys + 1),
                "concurrent confirmations did not create exactly one order, outbox job, status event, and idempotency record");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_applies_percentage_admin_fee() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, method, address, client| {
            let url = format!("http://{address}/checkout");
            let counts = || checkout_record_totals(&fixture.pool);
            let before = counts().await?;
            sqlx::query("UPDATE payment_methods SET admin_percent=10 WHERE id=$1").bind(method).execute(&fixture.pool).await?;
            let percent_key = Uuid::new_v4().to_string();
            let submit = |code, action| checkout_preview_form(
                &client, &url, &percent_key, "fixture-percent", "081234567890", code, action,
            ).send();
            let entry = client.get(&url).send().await?;
            anyhow::ensure!(entry.status() == StatusCode::OK, "percent entry form failed: {}", entry.status());
            let entry = entry.text().await?;
            anyhow::ensure!(entry.contains("<dd>Rp12.000</dd>") && entry.contains("<dd>Rp2.700</dd>")
                && entry.contains("<strong>Rp14.700</strong>"), "entry form kept the fixed fixture estimate");
            let edit = submit("", "edit").await?;
            anyhow::ensure!(edit.status() == StatusCode::OK, "percent edit form failed: {}", edit.status());
            let edit = edit.text().await?;
            anyhow::ensure!(edit.contains("<dd>Rp12.000</dd>") && edit.contains("<dd>Rp2.700</dd>") && edit.contains("<strong>Rp14.700</strong>"), "edit form lost the dynamic estimate");
            anyhow::ensure!(counts().await? == before, "entry or edit changed checkout records");
            let invalid_voucher = submit("NO-SUCH-CODE", "review").await?;
            anyhow::ensure!(invalid_voucher.status() == StatusCode::BAD_REQUEST, "unknown voucher during percent pricing returned {}", invalid_voucher.status());
            let invalid_voucher = invalid_voucher.text().await?;
            anyhow::ensure!(invalid_voucher.contains("<dd>Rp12.000</dd>") && invalid_voucher.contains("<dd>Rp2.700</dd>")
                && invalid_voucher.contains("<strong>Rp14.700</strong>"), "unknown voucher hid the no-voucher percent estimate breakdown");
            anyhow::ensure!(counts().await? == before, "rejected voucher review changed checkout records");
            let percent_review = submit("", "review").await?;
            anyhow::ensure!(percent_review.status() == StatusCode::OK, "percent review failed: {}", percent_review.status());
            let percent_review = percent_review.text().await?;
            anyhow::ensure!(percent_review.contains("<dd>Rp12.000</dd>") && percent_review.contains("<dd>Rp2.700</dd>")
                && percent_review.contains("<strong>Rp14.700</strong>"), "percent review did not price the admin fee from the product");
            anyhow::ensure!(counts().await? == before, "percentage fee review changed checkout records");
            let percent_confirm = submit("", "confirm").await?;
            anyhow::ensure!(percent_confirm.status() == StatusCode::CREATED, "percent confirmation failed: {}", percent_confirm.status());
            let percent_confirm = percent_confirm.text().await?;
            anyhow::ensure!(percent_confirm.contains("<dd>Rp2.700</dd>") && percent_confirm.contains("<strong>Rp14.700</strong>"),
                "percent confirmation changed the reviewed admin fee");
            let (orders, jobs, events, keys) = before;
            anyhow::ensure!(counts().await? == (orders + 1, jobs + 1, events + 1, keys + 1),
                "percentage fee confirmation did not create one order, outbox job, status event, and idempotency record");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_enforces_voucher_scope() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, _, address, client| {
            let url = format!("http://{address}/checkout");
            let phone = "081234567890";
            let counts = || checkout_record_totals(&fixture.pool);
            let (orders, jobs, events, keys) = counts().await?;
            let after_scoped_confirmations = (orders + 2, jobs + 2, events + 2, keys + 2);
            sqlx::query("UPDATE products SET category_id=(SELECT id FROM categories WHERE slug='checkout-game') WHERE code='CHECKOUT-TEST'")
                .execute(&fixture.pool).await?;
            sqlx::query("INSERT INTO vouchers(code,kind,discount_type,discount_value,max_uses,min_purchase,category_ids,operator_ids)
                         SELECT 'WEBCAT','discount','fixed',3000,1,0,ARRAY[category_id],ARRAY[]::uuid[] FROM products WHERE code='CHECKOUT-TEST'
                         UNION ALL
                         SELECT 'WEBOP','discount','fixed',3000,1,0,ARRAY[]::uuid[],ARRAY[operator_id] FROM products WHERE code='CHECKOUT-TEST'")
                .execute(&fixture.pool).await?;
            let voucher_key = Uuid::new_v4().to_string();
            let submit_code = |code, action| checkout_preview_form(
                &client, &url, &voucher_key, "fixture-voucher-form", phone, code, action,
            ).send();
            let unknown = submit_code("NO-SUCH-CODE", "review").await?;
            anyhow::ensure!(unknown.status() == StatusCode::BAD_REQUEST, "unknown voucher returned {}", unknown.status());
            let unknown = unknown.text().await?;
            anyhow::ensure!(unknown.contains("tidak ditemukan")
                && unknown.contains(&format!("name='key' value='{voucher_key}'"))
                && unknown.contains("name='target' value='fixture-voucher-form'")
                && unknown.contains("name='voucherCode' value='NO-SUCH-CODE'")
                && unknown.contains("<dt>Harga produk</dt><dd>Rp12.000</dd><dt>Biaya admin</dt><dd>Rp1.500</dd><dt>Estimasi total tanpa voucher</dt><dd><strong>Rp13.500</strong></dd>")
                && !unknown.contains("<dt>Invoice uji</dt>")
                && !unknown.contains("<dt>Voucher diskon</dt>"),
                "unknown voucher response changed retained inputs or no-voucher estimate: {unknown}");
            let invalid_key: Option<String> = sqlx::query_scalar(
                "SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1",
            ).bind(digest_guest_idempotency_key(
                fixture.app_state().session_token_hash_secret.as_bytes(), &voucher_key,
            )).fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(invalid_key.is_none(), "unknown voucher review left an idempotency row: {invalid_key:?}");
            let rejected = submit_code("NO-SUCH-CODE", "confirm").await?;
            anyhow::ensure!(rejected.status() == StatusCode::BAD_REQUEST,
                "unknown voucher confirmation returned {}", rejected.status());
            let rejected = rejected.text().await?;
            anyhow::ensure!(rejected.contains(&format!("name='key' value='{voucher_key}'"))
                && rejected.contains("name='voucherCode' value='NO-SUCH-CODE'")
                && !rejected.contains("<dt>Invoice uji</dt>"),
                "unknown voucher confirmation discarded the draft or displayed an invoice");
            let unknown_key: Option<String> = sqlx::query_scalar(
                "SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1",
            ).bind(digest_guest_idempotency_key(
                fixture.app_state().session_token_hash_secret.as_bytes(), &voucher_key,
            )).fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(unknown_key.is_none(), "unknown voucher confirmation left an idempotency row: {unknown_key:?}");
            anyhow::ensure!(counts().await? == (orders, jobs, events, keys), "unknown voucher changed checkout records");
            for code in ["WEBCAT", "WEBOP"] {
                let review = submit_code(code, "review").await?;
                anyhow::ensure!(review.status() == StatusCode::OK,
                    "matching scoped voucher {code} returned {}", review.status());
                let html = review.text().await?;
                anyhow::ensure!(html.contains(&format!("name='key' value='{voucher_key}'"))
                    && html.contains("name='target' value='fixture-voucher-form'")
                    && html.contains(&format!("name='voucherCode' value='{code}'"))
                    && html.contains(&format!("<dt>Harga produk</dt><dd>Rp12.000</dd><dt>Biaya admin</dt><dd>Rp1.500</dd><dt>Voucher diskon</dt><dd>{code}</dd><dt>Potongan</dt><dd>Rp3.000</dd><dt>Estimasi total</dt><dd><strong>Rp10.500</strong></dd>")),
                    "review did not preserve inputs and apply matching scoped voucher {code}: {html}");
                let scoped_key = Uuid::new_v4().to_string();
                let scoped_target = format!("fixture-{code}");
                let confirmation = checkout_preview_form(&client, &url, &scoped_key, &scoped_target, phone, code, "confirm").send().await?;
                anyhow::ensure!(confirmation.status() == StatusCode::CREATED,
                    "matching scoped voucher {code} confirmation returned {}", confirmation.status());
                let receipt = confirmation.text().await?;
                let (invoice, total, voucher_code, provider_amount): (String, i64, String, i64) = sqlx::query_as(
                    "SELECT gt.invoice_number, gt.total_amount, gt.discount_voucher_code, (po.payload->>'amount')::bigint
                     FROM guest_transactions gt JOIN provider_outbox po ON po.ref_id=gt.invoice_number WHERE gt.target=$1",
                ).bind(&scoped_target).fetch_one(&fixture.pool).await?;
                anyhow::ensure!(receipt.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd>", html_escape(&invoice)))
                    && receipt.contains(&format!("<dt>Voucher diskon</dt><dd>{code}</dd>"))
                    && total == 10_500 && voucher_code == code && provider_amount == 9_000,
                    "matching scoped voucher {code} did not persist its invoice and discounted provider amount");
                let scoped_uses: i64 = sqlx::query_scalar("SELECT used_count FROM vouchers WHERE code=$1")
                    .bind(code).fetch_one(&fixture.pool).await?;
                anyhow::ensure!(scoped_uses == 1, "matching scoped voucher {code} consumed {scoped_uses} uses");
                let scoped_order_counts = || sqlx::query_as::<_, (i64, i64)>(
                    "SELECT (SELECT count(*) FROM guest_transactions WHERE target=$1),
                            (SELECT count(*) FROM provider_outbox WHERE ref_id IN
                                (SELECT invoice_number FROM guest_transactions WHERE target=$1))",
                ).bind(&scoped_target).fetch_one(&fixture.pool);
                let scoped_counts = scoped_order_counts().await?;
                anyhow::ensure!(scoped_counts == (1, 1), "matching scoped voucher {code} did not create one order and provider job: {scoped_counts:?}");
                let replay = checkout_preview_form(&client, &url, &scoped_key, &scoped_target, phone, code, "confirm").send().await?;
                anyhow::ensure!(replay.status() == StatusCode::CREATED && replay.text().await? == receipt,
                    "matching scoped voucher {code} replay changed its saved receipt");
                let replay_uses: i64 = sqlx::query_scalar("SELECT used_count FROM vouchers WHERE code=$1")
                    .bind(code).fetch_one(&fixture.pool).await?;
                anyhow::ensure!(replay_uses == 1 && scoped_order_counts().await? == (1, 1),
                    "matching scoped voucher {code} replay duplicated quota, order, or provider job");
            }
            let uses: i64 = sqlx::query_scalar("SELECT sum(used_count)::bigint FROM vouchers WHERE code IN ('WEBCAT','WEBOP')")
                .fetch_one(&fixture.pool).await?;
            anyhow::ensure!(uses == 2 && counts().await? == after_scoped_confirmations,
                "the matching vouchers must consume two uses and create two checkout records of each kind: uses={uses}");
            sqlx::raw_sql("INSERT INTO categories(slug,name) VALUES('checkout-other','Other Checkout Category');
                           INSERT INTO operators(category_id,slug,name)
                               SELECT id,'checkout-other-operator','Other Checkout Operator' FROM categories WHERE slug='checkout-other';
                           INSERT INTO vouchers(code,kind,discount_type,discount_value,max_uses,min_purchase,category_ids,operator_ids)
                               SELECT 'OTHERCAT','discount','fixed',3000,1,0,ARRAY[id],ARRAY[]::uuid[] FROM categories WHERE slug='checkout-other'
                               UNION ALL
                               SELECT 'OTHEROP','discount','fixed',3000,1,0,ARRAY[]::uuid[],ARRAY[id] FROM operators WHERE slug='checkout-other-operator';")
                .execute(&fixture.pool).await?;
            for code in ["OTHERCAT", "OTHEROP"] {
                let review = submit_code(code, "review").await?;
                anyhow::ensure!(review.status() == StatusCode::BAD_REQUEST,
                    "review accepted mismatched voucher {code}: {}", review.status());
                let review = review.text().await?;
                anyhow::ensure!(review.contains("Voucher diskon tidak berlaku untuk produk ini")
                    && review.contains(&format!("name='key' value='{voucher_key}'"))
                    && review.contains(&format!("value='{code}'"))
                    && !review.contains("<dt>Invoice uji</dt>"),
                    "review did not retain mismatched voucher {code} or exposed an invoice");
                let confirmation = submit_code(code, "confirm").await?;
                anyhow::ensure!(confirmation.status() == StatusCode::BAD_REQUEST,
                    "confirmation accepted mismatched voucher {code}: {}", confirmation.status());
                let confirmation = confirmation.text().await?;
                anyhow::ensure!(confirmation.contains(&format!("name='key' value='{voucher_key}'"))
                    && confirmation.contains(&format!("value='{code}'"))
                    && !confirmation.contains("<dt>Invoice uji</dt>"),
                    "confirmation did not retain mismatched voucher {code} or exposed an invoice");
                let mismatched_key: Option<String> = sqlx::query_scalar(
                    "SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1",
                ).bind(digest_guest_idempotency_key(
                    fixture.app_state().session_token_hash_secret.as_bytes(), &voucher_key,
                )).fetch_optional(&fixture.pool).await?;
                anyhow::ensure!(mismatched_key.is_none(), "mismatched voucher {code} left an idempotency row: {mismatched_key:?}");
            }
            let uses: i64 = sqlx::query_scalar("SELECT sum(used_count)::bigint FROM vouchers WHERE code IN ('OTHERCAT','OTHEROP')")
                .fetch_one(&fixture.pool).await?;
            anyhow::ensure!(uses == 0 && counts().await? == after_scoped_confirmations,
                "mismatched vouchers consumed quota or changed checkout records: uses={uses}");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_revalidates_voucher_before_confirmation_and_preserves_receipt(
) -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, _, address, client| {
            let url = format!("http://{address}/checkout");
            let phone = "081234567890";
            sqlx::query("INSERT INTO categories(slug,name) VALUES('checkout-other','Other Checkout Category')")
                .execute(&fixture.pool).await?;
            sqlx::query("INSERT INTO vouchers(code,kind,discount_type,discount_value,max_uses,min_purchase,product_ids)
                         SELECT 'WEB3K','discount','fixed',4000,1,0,ARRAY[id] FROM products WHERE code='CHECKOUT-TEST'")
                .execute(&fixture.pool).await?;
            let voucher_key = Uuid::new_v4().to_string();
            let submit_code = |code, action| checkout_preview_form(
                &client, &url, &voucher_key, "fixture-voucher-form", phone, code, action,
            ).send();
            let counts = || checkout_record_totals(&fixture.pool);
            let before = counts().await?;
            let after_confirmation = (before.0 + 1, before.1 + 1, before.2 + 1, before.3 + 1);
            let voucher_review = submit_code("web3k", "review").await?;
            anyhow::ensure!(voucher_review.status() == StatusCode::OK, "voucher review failed: {}", voucher_review.status());
            let voucher_review = voucher_review.text().await?;
            anyhow::ensure!(voucher_review.contains("<dd>WEB3K</dd>") && voucher_review.contains("<dd>Rp4.000</dd>")
                && voucher_review.contains("<strong>Rp9.500</strong>"), "voucher review did not show the initial discounted estimate");
            let unused: i64 = sqlx::query_scalar("SELECT used_count FROM vouchers WHERE code='WEB3K'").fetch_one(&fixture.pool).await?;
            anyhow::ensure!(unused == 0 && counts().await? == before, "voucher review changed quota or checkout records");
            let voucher_edit = submit_code("web3k", "edit").await?;
            anyhow::ensure!(voucher_edit.status() == StatusCode::OK && voucher_edit.text().await?.contains("value='web3k'"),
                "editing did not retain the voucher code");
            sqlx::raw_sql("UPDATE vouchers SET product_ids=ARRAY[]::uuid[],
                              category_ids=ARRAY(SELECT id FROM categories WHERE slug='checkout-other')
                           WHERE code='WEB3K'")
                .execute(&fixture.pool).await?;
            let rejected = submit_code("web3k", "confirm").await?;
            anyhow::ensure!(rejected.status() == StatusCode::BAD_REQUEST,
                "confirmation accepted a voucher whose scope changed after review: {}", rejected.status());
            let rejected = rejected.text().await?;
            anyhow::ensure!(rejected.contains("value='web3k'")
                && !rejected.contains("<dt>Invoice uji</dt>"),
                "scope-change rejection discarded the voucher or exposed an invoice");
            let unused: i64 = sqlx::query_scalar("SELECT used_count FROM vouchers WHERE code='WEB3K'")
                .fetch_one(&fixture.pool).await?;
            let scope_key: Option<String> = sqlx::query_scalar(
                "SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1",
            ).bind(digest_guest_idempotency_key(
                fixture.app_state().session_token_hash_secret.as_bytes(), &voucher_key,
            )).fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(unused == 0 && counts().await? == before && scope_key.is_none(),
                "scope change rejection consumed quota or changed checkout records: {scope_key:?}");
            sqlx::raw_sql("UPDATE vouchers SET category_ids=ARRAY[]::uuid[],
                              product_ids=ARRAY(SELECT id FROM products WHERE code='CHECKOUT-TEST')
                           WHERE code='WEB3K'")
                .execute(&fixture.pool).await?;
            let refreshed_review = submit_code("web3k", "review").await?;
            anyhow::ensure!(refreshed_review.status() == StatusCode::OK
                && refreshed_review.text().await?.contains("<strong>Rp9.500</strong>"),
                "voucher review did not recover after restoring scope");
            sqlx::query("UPDATE vouchers SET expires_at=now()-interval '1 hour' WHERE code='WEB3K'")
                .execute(&fixture.pool).await?;
            let expired = submit_code("web3k", "confirm").await?;
            anyhow::ensure!(expired.status() == StatusCode::BAD_REQUEST,
                "confirmation accepted an expired voucher: {}", expired.status());
            let expired = expired.text().await?;
            anyhow::ensure!(expired.contains("value='web3k'")
                && !expired.contains("<dt>Invoice uji</dt>"),
                "expired voucher rejection discarded the code or exposed an invoice");
            let expired_uses: i64 = sqlx::query_scalar("SELECT used_count FROM vouchers WHERE code='WEB3K'")
                .fetch_one(&fixture.pool).await?;
            anyhow::ensure!(expired_uses == 0 && counts().await? == before,
                "expired voucher confirmation consumed quota or changed checkout records");
            let expired_key: Option<String> = sqlx::query_scalar(
                "SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1",
            ).bind(digest_guest_idempotency_key(
                fixture.app_state().session_token_hash_secret.as_bytes(), &voucher_key,
            )).fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(expired_key.is_none(), "expired voucher rejection left an idempotency row: {expired_key:?}");
            sqlx::query("UPDATE vouchers SET expires_at=NULL,discount_value=3000 WHERE code='WEB3K'")
                .execute(&fixture.pool).await?;
            let voucher_confirm = submit_code("web3k", "confirm").await?;
            anyhow::ensure!(voucher_confirm.status() == StatusCode::CREATED, "voucher confirmation failed: {}", voucher_confirm.status());
            let confirmed = voucher_confirm.text().await?;
            anyhow::ensure!(confirmed.contains("<dd>Rp12.000</dd>") && confirmed.contains("<dd>WEB3K</dd>")
                && confirmed.contains("<dd>Rp3.000</dd>") && confirmed.contains("<dd><strong>Rp10.500</strong></dd>"),
                "confirmation did not recalculate the total using the updated voucher value");
            let (scoped_invoice, scoped_provider): (String, i64) = sqlx::query_as(
                "SELECT gt.invoice_number, (po.payload->>'amount')::bigint
                 FROM guest_transactions gt JOIN provider_outbox po ON po.ref_id=gt.invoice_number
                 WHERE gt.target='fixture-voucher-form'",
            ).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(confirmed.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd>", html_escape(&scoped_invoice)))
                && scoped_provider == 9_000,
                "scoped voucher confirmation did not persist its invoice or discounted provider amount");
            let restored_key = digest_guest_idempotency_key(
                fixture.app_state().session_token_hash_secret.as_bytes(), &voucher_key,
            );
            let restored_checkout: Option<(String, i32, Uuid, serde_json::Value)> = sqlx::query_as(
                "SELECT i.state,i.response_status,i.transaction_id,i.response_body
                 FROM guest_checkout_idempotency i WHERE i.idempotency_key=$1",
            ).bind(restored_key).fetch_optional(&fixture.pool).await?;
            let restored_order: Uuid = sqlx::query_scalar("SELECT id FROM guest_transactions WHERE invoice_number=$1")
                .bind(&scoped_invoice).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(matches!(restored_checkout.as_ref(), Some((state, 201, id, body))
                if state == "completed" && *id == restored_order
                    && body.pointer("/transaction/invoiceNumber").and_then(|v| v.as_str()) == Some(scoped_invoice.as_str())
                    && body.pointer("/paymentInfo/totalAmount").and_then(|v| v.as_i64()) == Some(10_500)),
                "restored voucher did not complete the original key with its invoice and total: {restored_checkout:?}");
            anyhow::ensure!(counts().await? == after_confirmation,
                "restored voucher confirmation did not create one checkout record of each kind");
            sqlx::query("UPDATE vouchers SET discount_value=1000,max_uses=2,is_redeemed=false WHERE code='WEB3K'")
                .execute(&fixture.pool).await?;
            let repriced_review = submit_code("web3k", "review").await?;
            anyhow::ensure!(repriced_review.status() == StatusCode::OK
                && repriced_review.text().await?.contains("<dt>Estimasi total</dt><dd><strong>Rp12.500</strong></dd>"),
                "review did not reflect the updated voucher value");
            let repriced_replay = submit_code("web3k", "confirm").await?;
            anyhow::ensure!(repriced_replay.status() == StatusCode::CREATED && repriced_replay.text().await? == confirmed,
                "changing the voucher value changed the original receipt");
            let replay_provider: i64 = sqlx::query_scalar("SELECT (payload->>'amount')::bigint FROM provider_outbox WHERE ref_id=$1")
                .bind(&scoped_invoice).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(replay_provider == scoped_provider,
                "changing voucher value rewrote the completed order's provider amount");
            sqlx::query("UPDATE vouchers SET is_archived=true,max_uses=1,is_redeemed=(used_count>=1) WHERE code='WEB3K'")
                .execute(&fixture.pool).await?;
            let archived_review = submit_code("web3k", "review").await?;
            anyhow::ensure!(archived_review.status() == StatusCode::BAD_REQUEST,
                "archived voucher was still available for review: {}", archived_review.status());
            let archived_review = archived_review.text().await?;
            anyhow::ensure!(archived_review.contains("Kode voucher diskon tidak ditemukan")
                && archived_review.contains(&format!("name='key' value='{voucher_key}'"))
                && archived_review.contains("value='web3k'")
                && !archived_review.contains("<dt>Invoice uji</dt>"),
                "archived voucher review failed to retain its form or exposed an invoice");
            let (invoice, total, discount, provider_amount): (String, i64, i64, i64) = sqlx::query_as(
                "SELECT gt.invoice_number, gt.total_amount, gt.discount_amount, (po.payload->>'amount')::bigint
                 FROM guest_transactions gt JOIN provider_outbox po ON po.ref_id=gt.invoice_number
                 WHERE gt.target='fixture-voucher-form'",
            ).fetch_one(&fixture.pool).await?;
            let lookup = client.post(format!("http://{address}/check-transaction"))
                .header("host", "127.0.0.1:19012").header("origin", "http://127.0.0.1:19012")
                .header("referer", "http://127.0.0.1:19012/check-transaction")
                .form(&[("invoiceNumber", invoice.as_str()), ("whatsapp", phone)]).send().await?;
            anyhow::ensure!(lookup.status() == StatusCode::OK, "voucher lookup failed: {}", lookup.status());
            let lookup = lookup.text().await?;
            anyhow::ensure!(lookup.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd>", html_escape(&invoice)))
                && lookup.contains("<dd>Rp12.000</dd>") && lookup.contains("<dd>WEB3K</dd>")
                && lookup.contains("<dd>Rp3.000</dd>") && lookup.contains("<dd><strong>Rp10.500</strong></dd>"),
                "voucher lookup hid the saved invoice or discount after archival");
            let replay = submit_code("web3k", "confirm").await?;
            anyhow::ensure!(replay.status() == StatusCode::CREATED, "archived voucher blocked confirmation replay: {}", replay.status());
            let replay = replay.text().await?;
            anyhow::ensure!(replay == confirmed
                && replay.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd>", html_escape(&invoice)))
                && total == 10_500 && discount == 3_000 && provider_amount == 9_000,
                "archived voucher replay changed the saved receipt, invoice, or provider amount");
            let provider_after_archive: i64 = sqlx::query_scalar("SELECT (payload->>'amount')::bigint FROM provider_outbox WHERE ref_id=$1")
                .bind(&invoice).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(provider_after_archive == provider_amount,
                "archiving voucher changed the completed order's provider payload");
            let changed_voucher = submit_code("NO-SUCH-CODE", "confirm").await?;
            anyhow::ensure!(changed_voucher.status() == StatusCode::CONFLICT,
                "changing the voucher on a completed checkout returned {}", changed_voucher.status());
            let changed_voucher = changed_voucher.text().await?;
            anyhow::ensure!(!changed_voucher.contains(&html_escape(&invoice))
                && !changed_voucher.contains("<dt>Total</dt>"),
                "conflicting voucher change exposed the completed invoice or receipt");
            let consumed: (i64, bool) = sqlx::query_as("SELECT used_count,is_redeemed FROM vouchers WHERE code='WEB3K'")
                .fetch_one(&fixture.pool).await?;
            anyhow::ensure!(consumed == (1, true), "voucher confirmation consumed the wrong quota: {consumed:?}");
            anyhow::ensure!(counts().await? == after_confirmation,
                "voucher updates, replay, conflict, or lookup changed checkout records");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_preserves_fixed_flash_price_on_replay() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, _, address, client| {
            let flash_sale_form_id = seed_single_unit_flash(&fixture.pool).await?;
            let key = Uuid::new_v4().to_string();
            let url = format!("http://{address}/checkout");
            let submit = |action| checkout_preview_form(&client, &url, &key, "fixture-flash-form", "081234567890", "", action).send();
            let counts = || checkout_record_totals(&fixture.pool);
            let (orders, jobs, events, keys) = counts().await?;
            let flash_review = submit("review").await?;
            anyhow::ensure!(flash_review.status() == StatusCode::OK, "flash form review failed: {}", flash_review.status());
            let flash_review = flash_review.text().await?;
            anyhow::ensure!(flash_review.contains("<dd>Rp10.000</dd>") && flash_review.contains("<strong>Rp11.500</strong>")
                && flash_review.contains("estimasi dapat berubah jika stok habis"), "flash form review omitted the stock recheck notice");
            let sold = || sqlx::query_scalar::<_, i64>("SELECT sold_count FROM content_flash_products WHERE flash_sale_id=$1")
                .bind(flash_sale_form_id).fetch_one(&fixture.pool);
            anyhow::ensure!(sold().await? == 0 && counts().await? == (orders, jobs, events, keys),
                "flash review consumed stock or created checkout records");
            let flash_confirm = submit("confirm").await?;
            anyhow::ensure!(flash_confirm.status() == StatusCode::CREATED, "flash form confirmation failed: {}", flash_confirm.status());
            let flash_confirm = flash_confirm.text().await?;
            anyhow::ensure!(flash_confirm.contains("<dd>Rp10.000</dd>") && flash_confirm.contains("<strong>Rp11.500</strong>"), "flash confirmation did not keep the reviewed price");
            let (flash_invoice, flash_id, flash_provider_amount): (String, Option<String>, i64) = sqlx::query_as(
                "SELECT gt.invoice_number, gt.flash_sale_id, (po.payload->>'amount')::bigint
                 FROM guest_transactions gt JOIN provider_outbox po ON po.ref_id=gt.invoice_number
                 WHERE gt.target='fixture-flash-form'",
            ).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(flash_confirm.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd>", html_escape(&flash_invoice)))
                && flash_id.as_deref() == Some(flash_sale_form_id.to_string().as_str())
                && flash_provider_amount == 10_000,
                "flash confirmation did not persist its invoice, reservation, and Rp10.000 provider amount");
            let after_confirmation = (orders + 1, jobs + 1, events + 1, keys + 1);
            anyhow::ensure!(sold().await? == 1 && counts().await? == after_confirmation,
                "flash confirmation must consume one unit and create one checkout record of each kind");
            let flash_replay = submit("confirm").await?;
            anyhow::ensure!(flash_replay.status() == StatusCode::CREATED, "sold-out flash offer blocked confirmation replay: {}", flash_replay.status());
            anyhow::ensure!(flash_replay.text().await? == flash_confirm, "flash replay changed the saved receipt");
            anyhow::ensure!(sold().await? == 1 && counts().await? == after_confirmation,
                "flash replay changed stock or checkout records");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_prices_percentage_flash_until_sold_out() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, _, address, client| {
            let flash_sale_id = seed_single_unit_flash(&fixture.pool).await?;
            sqlx::query("UPDATE content_flash_products SET discount_type='percentage',discount_value=1 WHERE flash_sale_id=$1")
                .bind(flash_sale_id).execute(&fixture.pool).await?;
            let key = Uuid::new_v4().to_string();
            let url = format!("http://{address}/checkout");
            let submit = |action| checkout_preview_form(&client, &url, &key, "fixture-rounding-flash", "081234567890", "", action).send();
            let counts = || checkout_record_totals(&fixture.pool);
            let (orders, jobs, events, keys) = counts().await?;
            let rounding_flash_review = submit("review").await?;
            anyhow::ensure!(rounding_flash_review.status() == StatusCode::OK, "rounding flash review failed: {}", rounding_flash_review.status());
            let rounding_flash_review = rounding_flash_review.text().await?;
            anyhow::ensure!(rounding_flash_review.contains("<strong>Rp13.380</strong>"), "percentage flash estimate did not apply its discount");
            let rounding_flash_confirm = submit("confirm").await?;
            anyhow::ensure!(rounding_flash_confirm.status() == StatusCode::CREATED, "rounding flash confirmation failed: {}", rounding_flash_confirm.status());
            let rounding_receipt = rounding_flash_confirm.text().await?;
            let (rounded_amount, rounded_total, rounded_provider): (i64, i64, i64) = sqlx::query_as(
                "SELECT gt.amount, gt.total_amount, (po.payload->>'amount')::bigint
                 FROM guest_transactions gt JOIN provider_outbox po ON po.ref_id=gt.invoice_number
                 WHERE gt.target='fixture-rounding-flash'",
            ).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(rounding_receipt.contains("<dt>Harga produk</dt><dd>Rp11.880</dd>")
                && rounding_receipt.contains("<dt>Total</dt><dd><strong>Rp13.380</strong></dd>")
                && rounded_amount == 11_880 && rounded_total == 13_380 && rounded_provider == 11_880,
                "rounded flash confirmation did not persist Rp11.880 and exclude the payment fee");
            let flash_id: Option<String> = sqlx::query_scalar("SELECT flash_sale_id FROM guest_transactions WHERE target='fixture-rounding-flash'").fetch_one(&fixture.pool).await?;
            let sold: i64 = sqlx::query_scalar("SELECT sold_count FROM content_flash_products WHERE flash_sale_id=$1").bind(flash_sale_id).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(flash_id.as_deref() == Some(flash_sale_id.to_string().as_str()) && sold == 1,
                "rounding flash sale was not reserved");
            let after_confirmation = (orders + 1, jobs + 1, events + 1, keys + 1);
            anyhow::ensure!(counts().await? == after_confirmation, "percentage flash confirmation did not create one checkout record of each kind");
            let sold_out = checkout_preview_form(&client, &url, &Uuid::new_v4().to_string(), "fixture-flash-form-sold-out", "081234567890", "", "review").send().await?;
            anyhow::ensure!(sold_out.status() == StatusCode::OK, "sold-out flash review failed: {}", sold_out.status());
            let sold_out = sold_out.text().await?;
            anyhow::ensure!(sold_out.contains("<strong>Rp13.500</strong>"), "sold-out flash review did not return to the base total");
            anyhow::ensure!(counts().await? == after_confirmation, "sold-out flash review changed checkout records");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_assigns_unique_code_only_on_confirmation() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, method, address, client| {
            let url = format!("http://{address}/checkout");
            let phone = "081234567890";
            sqlx::query("UPDATE payment_methods SET use_unique_code=true WHERE id=$1").bind(method).execute(&fixture.pool).await?;
            let unique_key = Uuid::new_v4().to_string();
            let submit = |action| checkout_preview_form(
                &client, &url, &unique_key, "fixture-unique", phone, "", action,
            ).send();
            let counts = || checkout_record_totals(&fixture.pool);
            let (orders, jobs, events, keys) = counts().await?;
            let after_confirmation = (orders + 1, jobs + 1, events + 1, keys + 1);
            let unique_review = submit("review").await?;
            anyhow::ensure!(unique_review.status() == StatusCode::OK, "unique-code review failed: {}", unique_review.status());
            let unique_review = unique_review.text().await?;
            anyhow::ensure!(unique_review.contains("<strong>Rp13.500</strong>") && unique_review.contains("Kode unik Rp100–Rp999") && !unique_review.contains("<dt>Kode unik</dt>"), "review predicted an assigned unique code");
            anyhow::ensure!(counts().await? == (orders, jobs, events, keys),
                "unique-code review changed checkout records");
            let unique_confirm = submit("confirm").await?;
            anyhow::ensure!(unique_confirm.status() == StatusCode::CREATED, "unique-code confirmation failed: {}", unique_confirm.status());
            let unique_confirm = unique_confirm.text().await?;
            let (unique_code, unique_total, unique_invoice, unique_provider): (i64, i64, String, i64) = sqlx::query_as(
                "SELECT gt.unique_code, gt.total_amount, gt.invoice_number, (po.payload->>'amount')::bigint
                 FROM guest_transactions gt JOIN provider_outbox po ON po.ref_id=gt.invoice_number
                 WHERE gt.target='fixture-unique'",
            ).fetch_one(&fixture.pool).await?;
            anyhow::ensure!((100..=999).contains(&unique_code) && unique_total == 13_500 + unique_code
                && unique_provider == 12_000,
                "stored unique code changed the product amount or total: code={unique_code}, total={unique_total}, provider={unique_provider}");
            let total_label = format_price(unique_total);
            anyhow::ensure!(unique_confirm.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd>", html_escape(&unique_invoice)))
                && unique_confirm.contains(&format!("<dt>Kode unik</dt><dd>Rp{unique_code}</dd>"))
                && unique_confirm.contains(&format!("<strong>Rp{total_label}</strong>")),
                "confirmation hid the stored unique code or total");
            anyhow::ensure!(counts().await? == after_confirmation,
                "unique-code confirmation did not create one order, provider job, status event, and idempotency record");
            let unique_lookup = client.post(format!("http://{address}/check-transaction")).header("host", "127.0.0.1:19012").header("origin", "http://127.0.0.1:19012").header("referer", "http://127.0.0.1:19012/check-transaction").form(&[("invoiceNumber", unique_invoice.as_str()), ("whatsapp", phone)]).send().await?;
            anyhow::ensure!(unique_lookup.status() == StatusCode::OK, "unique-code lookup failed: {}", unique_lookup.status());
            let unique_lookup = unique_lookup.text().await?;
            anyhow::ensure!(unique_lookup.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd>", html_escape(&unique_invoice)))
                && unique_lookup.contains(&format!("<dt>Kode unik</dt><dd>Rp{unique_code}</dd>"))
                && unique_lookup.contains(&format!("<strong>Rp{total_label}</strong>")),
                "lookup hid the stored unique code, invoice, or total");
            anyhow::ensure!(counts().await? == after_confirmation,
                "unique-code invoice lookup changed checkout records");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_preserves_capped_voucher_and_rounded_fee() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, method, address, client| {
            let url = format!("http://{address}/checkout");
            let lookup_url = format!("http://{address}/check-transaction");
            let phone = "081234567890";
            sqlx::query("UPDATE payment_methods SET admin_percent=10 WHERE id=$1").bind(method).execute(&fixture.pool).await?;
            sqlx::query("INSERT INTO vouchers(code,kind,discount_type,discount_value,max_discount,max_uses,min_purchase) VALUES('PCT3K','discount','percentage',20,3000,1,0)").execute(&fixture.pool).await?;
            let combined_key = Uuid::new_v4().to_string();
            let submit = |action| checkout_preview_form(
                &client, &url, &combined_key, "fixture-voucher-percent", phone, "PCT3K", action,
            ).send();
            let counts = || checkout_record_totals(&fixture.pool);
            let before = counts().await?;
            let after = (before.0 + 1, before.1 + 1, before.2 + 1, before.3 + 1);
            let below_cap = submit("review").await?;
            anyhow::ensure!(below_cap.status() == StatusCode::OK, "below-cap voucher review failed: {}", below_cap.status());
            let below_cap = below_cap.text().await?;
            anyhow::ensure!(below_cap.contains(&format!("name='key' value='{combined_key}'"))
                && below_cap.contains("name='target' value='fixture-voucher-percent'")
                && below_cap.contains("name='voucherCode' value='PCT3K'")
                && below_cap.contains("<dt>Harga produk</dt><dd>Rp12.000</dd><dt>Biaya admin</dt><dd>Rp2.460</dd><dt>Voucher diskon</dt><dd>PCT3K</dd><dt>Potongan</dt><dd>Rp2.400</dd><dt>Estimasi total</dt><dd><strong>Rp12.060</strong></dd>"),
                "below-cap voucher review changed retained inputs or its price/fee basis");
            let uses: i64 = sqlx::query_scalar("SELECT used_count FROM vouchers WHERE code='PCT3K'")
                .fetch_one(&fixture.pool).await?;
            anyhow::ensure!(uses == 0 && counts().await? == before,
                "below-cap review consumed voucher quota or changed checkout records");
            sqlx::query("UPDATE vouchers SET discount_value=50 WHERE code='PCT3K'")
                .execute(&fixture.pool).await?;
            sqlx::query("UPDATE payment_methods SET admin_percent=10.005 WHERE id=$1")
                .bind(method).execute(&fixture.pool).await?;
            let combined = submit("review").await?;
            anyhow::ensure!(combined.status() == StatusCode::OK, "combined voucher review failed: {}", combined.status());
            let combined = combined.text().await?;
            anyhow::ensure!(combined.contains(&format!("name='key' value='{combined_key}'"))
                && combined.contains("name='target' value='fixture-voucher-percent'")
                && combined.contains("name='voucherCode' value='PCT3K'")
                && combined.contains("<dt>Harga produk</dt><dd>Rp12.000</dd><dt>Biaya admin</dt><dd>Rp2.401</dd><dt>Voucher diskon</dt><dd>PCT3K</dd><dt>Potongan</dt><dd>Rp3.000</dd><dt>Estimasi total</dt><dd><strong>Rp11.401</strong></dd>"),
                "capped voucher review changed retained inputs, cap, or rounded fee basis: {combined}");
            anyhow::ensure!(counts().await? == before, "capped voucher review changed checkout records");
            let combined_confirm = submit("confirm").await?;
            anyhow::ensure!(combined_confirm.status() == StatusCode::CREATED, "combined voucher confirmation failed: {}", combined_confirm.status());
            let combined_confirm = combined_confirm.text().await?;
            anyhow::ensure!(combined_confirm.contains("<dt>Biaya admin</dt><dd>Rp2.401</dd>")
                && combined_confirm.contains("<dt>Potongan</dt><dd>Rp3.000</dd>")
                && combined_confirm.contains("<dt>Total</dt><dd><strong>Rp11.401</strong></dd>"),
                "confirmation did not preserve the capped discount and rounded fee");
            anyhow::ensure!(counts().await? == after,
                "confirmation did not persist exactly one order, outbox job, status event, and idempotency record");
            sqlx::query("UPDATE payment_methods SET admin_percent=10 WHERE id=$1")
                .bind(method).execute(&fixture.pool).await?;
            let (rounded_invoice, rounded_discount, rounded_fee, rounded_total, rounded_provider):
                (String, i64, i64, i64, i64) = sqlx::query_as(
                "SELECT gt.invoice_number, gt.discount_amount, gt.admin_fee, gt.total_amount,
                        (po.payload->>'amount')::bigint
                 FROM guest_transactions gt JOIN provider_outbox po ON po.ref_id=gt.invoice_number
                 WHERE gt.target='fixture-voucher-percent'",
            ).fetch_one(&fixture.pool).await?;
            let rounded_lookup = client.post(&lookup_url)
                .header("host", "127.0.0.1:19012")
                .header("origin", "http://127.0.0.1:19012")
                .header("referer", "http://127.0.0.1:19012/check-transaction")
                .form(&[("invoiceNumber", rounded_invoice.as_str()), ("whatsapp", phone)])
                .send().await?;
            anyhow::ensure!(rounded_lookup.status() == StatusCode::OK,
                "rounded invoice lookup returned {}", rounded_lookup.status());
            let rounded_lookup = rounded_lookup.text().await?;
            anyhow::ensure!(rounded_lookup.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd><dt>Harga produk</dt><dd>Rp12.000</dd><dt>Biaya admin</dt><dd>Rp2.401</dd><dt>Voucher diskon</dt><dd>PCT3K</dd><dt>Potongan</dt><dd>Rp3.000</dd><dt>Total</dt><dd><strong>Rp11.401</strong></dd>", html_escape(&rounded_invoice))),
                "invoice lookup changed the saved capped voucher breakdown");
            anyhow::ensure!(combined_confirm.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd><dt>Harga produk</dt><dd>Rp12.000</dd><dt>Biaya admin</dt><dd>Rp2.401</dd><dt>Voucher diskon</dt><dd>PCT3K</dd><dt>Potongan</dt><dd>Rp3.000</dd><dt>Total</dt><dd><strong>Rp11.401</strong></dd>", html_escape(&rounded_invoice)))
                && rounded_discount == 3_000 && rounded_fee == 2_401 && rounded_total == 11_401
                && rounded_provider == 9_000,
                "capped voucher checkout did not render its invoice and persist the rounded fee without adding it to provider amount");
            let rounded_replay = submit("confirm").await?;
            anyhow::ensure!(rounded_replay.status() == StatusCode::CREATED
                && rounded_replay.text().await? == combined_confirm,
                "confirmation replay changed the receipt after the payment rate changed");
            let uses: i64 = sqlx::query_scalar("SELECT used_count FROM vouchers WHERE code='PCT3K'")
                .fetch_one(&fixture.pool).await?;
            anyhow::ensure!(uses == 1 && counts().await? == after,
                "invoice lookup or confirmation replay changed voucher usage or checkout records");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_recovers_after_flash_voucher_rollback() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, method, address, client| {
            let url = format!("http://{address}/checkout");
            let lookup_url = format!("http://{address}/check-transaction");
            let phone = "081234567890";
            sqlx::query("UPDATE products SET category_id=(SELECT id FROM categories WHERE slug='checkout-game') WHERE code='CHECKOUT-TEST'")
                .execute(&fixture.pool).await?;
            let prior = checkout_preview_form(&client, &url, &Uuid::new_v4().to_string(), "fixture-before-closure", phone, "", "confirm")
                .send().await?;
            anyhow::ensure!(prior.status() == StatusCode::CREATED,
                "could not create the invoice for gate testing: {}", prior.status());
            let prior_invoice: String = sqlx::query_scalar(
                "SELECT invoice_number FROM guest_transactions WHERE target='fixture-before-closure'",
            ).fetch_one(&fixture.pool).await?;
            let counts = || checkout_record_totals(&fixture.pool);
            let before = counts().await?;
            let after = (before.0 + 1, before.1 + 1, before.2 + 1, before.3 + 1);
            sqlx::query("UPDATE payment_methods SET admin_percent=10 WHERE id=$1")
                .bind(method).execute(&fixture.pool).await?;
            let combined_flash_sale_id = seed_single_unit_flash(&fixture.pool).await?;
            sqlx::query("INSERT INTO vouchers(code,kind,discount_type,discount_value,max_uses,min_purchase) VALUES('FLV1K','discount','percentage',10,1,0)").execute(&fixture.pool).await?;
            let combined_flash_key = Uuid::new_v4().to_string();
            let submit = |action| checkout_preview_form(
                &client, &url, &combined_flash_key, "fixture-combined-flash", phone, "FLV1K", action,
            ).send();
            let combined_flash = submit("review").await?;
            anyhow::ensure!(combined_flash.status() == StatusCode::OK, "flash voucher review failed: {}", combined_flash.status());
            let combined_flash = combined_flash.text().await?;
            anyhow::ensure!(combined_flash.contains(&format!("name='key' value='{combined_flash_key}'"))
                && combined_flash.contains("name='target' value='fixture-combined-flash'")
                && combined_flash.contains("name='voucherCode' value='FLV1K'")
                && combined_flash.contains("<dt>Harga produk</dt><dd>Rp10.000</dd><dt>Biaya admin</dt><dd>Rp2.400</dd><dt>Voucher diskon</dt><dd>FLV1K</dd><dt>Potongan</dt><dd>Rp1.000</dd><dt>Estimasi total</dt><dd><strong>Rp11.400</strong></dd>"),
                "flash voucher review changed the retained inputs or estimate: {combined_flash}");
            let review_key: Option<String> = sqlx::query_scalar(
                "SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1",
            ).bind(digest_guest_idempotency_key(
                fixture.app_state().session_token_hash_secret.as_bytes(), &combined_flash_key,
            )).fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(review_key.is_none(), "checkout review created an idempotency row: {review_key:?}");
            let confirm_combined_flash = || submit("confirm");
            let flash_and_voucher_counts = || sqlx::query_as::<_, (i64, i64)>(
                "SELECT (SELECT sold_count FROM content_flash_products WHERE flash_sale_id=$1), (SELECT used_count FROM vouchers WHERE code='FLV1K')",
            ).bind(combined_flash_sale_id).fetch_one(&fixture.pool);
            anyhow::ensure!(flash_and_voucher_counts().await? == (0, 0) && counts().await? == before,
                "initial review changed stock, quota, or checkout records");
            sqlx::query("INSERT INTO site_settings(key,value) VALUES('maintenanceMessage',to_jsonb($1::text)) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value")
                .bind("Pemeliharaan: katalog & pembayaran <sementara>.").execute(&fixture.pool).await?;
            for (label, toggles, expected, message) in [
                ("maintenanceMode", &[("maintenanceMode", true)][..], StatusCode::SERVICE_UNAVAILABLE, "Pemeliharaan: katalog &amp; pembayaran &lt;sementara&gt;."),
                ("guestCheckoutEnabled", &[("guestCheckoutEnabled", false)][..], StatusCode::FORBIDDEN, "Checkout tamu sedang dinonaktifkan."),
                ("both gates", &[("maintenanceMode", true), ("guestCheckoutEnabled", false)][..], StatusCode::SERVICE_UNAVAILABLE, "Pemeliharaan: katalog &amp; pembayaran &lt;sementara&gt;."),
            ] {
                let mut previous_settings = Vec::with_capacity(toggles.len());
                let upsert = "INSERT INTO site_settings(key,value) VALUES($1,$2) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value";
                for &(setting, value) in toggles {
                    let previous: Option<serde_json::Value> = sqlx::query_scalar("SELECT value FROM site_settings WHERE key=$1")
                        .bind(setting).fetch_optional(&fixture.pool).await?;
                    previous_settings.push((setting, previous));
                    sqlx::query(upsert).bind(setting).bind(serde_json::Value::Bool(value)).execute(&fixture.pool).await?;
                }
                let blocked = confirm_combined_flash().await?;
                anyhow::ensure!(blocked.status() == expected,
                    "{label} should block an unfinished confirmation with {expected}, got {}", blocked.status());
                let blocked_page = blocked.text().await?;
                for action in ["review", "edit"] {
                    let response = submit(action).await?;
                    anyhow::ensure!(response.status() == expected && response.text().await? == blocked_page,
                        "{label} returned a different closure response for {action}");
                }
                let entry = client.get(&url).send().await?;
                anyhow::ensure!(entry.status() == expected,
                    "{label} should block the blank checkout form with {expected}, got {}", entry.status());
                let entry = entry.text().await?;
                let visible_invoice = html_escape(&prior_invoice);
                anyhow::ensure!(entry == blocked_page && entry.contains(message) && !entry.contains("<form")
                    && !entry.contains(&visible_invoice)
                    && entry.contains("<a href='/check-transaction'>Cek status invoice uji</a>"),
                    "{label} exposed an order form or existing invoice in its closure notice");
                let lookup = client.post(&lookup_url)
                    .header("host", "127.0.0.1:19012")
                    .header("origin", "http://127.0.0.1:19012")
                    .header("referer", "http://127.0.0.1:19012/check-transaction")
                    .form(&[("invoiceNumber", prior_invoice.as_str()), ("whatsapp", phone)])
                    .send().await?;
                anyhow::ensure!(lookup.status() == StatusCode::OK, "{label} blocked an existing invoice lookup during closure: {}", lookup.status());
                let lookup = lookup.text().await?;
                anyhow::ensure!(lookup.contains(&format!("<dt>Invoice uji</dt><dd>{visible_invoice}</dd>"))
                    && lookup.contains("<dt>Total</dt><dd><strong>Rp13.500</strong></dd>"),
                    "{label} changed the saved invoice breakdown during closure");
                if label == "both gates" {
                    sqlx::query(upsert).bind("maintenanceMode").bind(serde_json::Value::Bool(false))
                        .execute(&fixture.pool).await?;
                    let still_closed = client.get(&url).send().await?;
                    anyhow::ensure!(still_closed.status() == StatusCode::FORBIDDEN,
                        "clearing maintenance reopened the form while guest checkout was still disabled");
                    let still_closed = still_closed.text().await?;
                    anyhow::ensure!(still_closed.contains("Checkout tamu sedang dinonaktifkan.")
                        && still_closed.contains("<a href='/check-transaction'>Cek status invoice uji</a>")
                        && !still_closed.contains("<form") && !still_closed.contains(&visible_invoice)
                        && !still_closed.contains("Pemeliharaan: katalog"),
                        "clearing maintenance exposed the form, invoice, or maintenance notice");

                    sqlx::query(upsert).bind("maintenanceMode").bind(serde_json::Value::Bool(true))
                        .execute(&fixture.pool).await?;
                    sqlx::query(upsert).bind("guestCheckoutEnabled").bind(serde_json::Value::Bool(true))
                        .execute(&fixture.pool).await?;
                    let entry = client.get(&url).send().await?;
                    anyhow::ensure!(entry.status() == StatusCode::SERVICE_UNAVAILABLE, "enabling guest checkout changed maintenance status: {}", entry.status());
                    let entry = entry.text().await?;
                    anyhow::ensure!(entry == blocked_page
                        && entry.contains("Pemeliharaan: katalog &amp; pembayaran &lt;sementara&gt;.")
                        && entry.contains("<a href='/check-transaction'>Cek status invoice uji</a>")
                        && !entry.contains("<form") && !entry.contains(&visible_invoice),
                        "enabling guest checkout changed the maintenance closure page");
                    let confirmation = confirm_combined_flash().await?;
                    anyhow::ensure!(confirmation.status() == StatusCode::SERVICE_UNAVAILABLE
                        && confirmation.text().await? == blocked_page,
                        "enabling guest checkout changed the confirmation response while maintenance was still active");
                    sqlx::query("UPDATE payment_methods SET admin_fee=1600 WHERE id=$1")
                        .bind(method).execute(&fixture.pool).await?;
                }
                for (setting, previous) in previous_settings {
                    if let Some(previous) = previous {
                        sqlx::query(upsert).bind(setting).bind(previous).execute(&fixture.pool).await?;
                    } else {
                        sqlx::query("DELETE FROM site_settings WHERE key=$1").bind(setting).execute(&fixture.pool).await?;
                    }
                }
            }
            let reopened = client.get(&url).send().await?;
            anyhow::ensure!(reopened.status() == StatusCode::OK
                && reopened.text().await?.contains("<button name='action' value='review'>Tinjau pesanan uji</button>"),
                "restoring both settings did not reopen the checkout form");
            let resumed_review = submit("review").await?;
            anyhow::ensure!(resumed_review.status() == StatusCode::OK,
                "draft review after reopening returned {}", resumed_review.status());
            let resumed_review = resumed_review.text().await?;
            anyhow::ensure!(resumed_review.contains(&format!("name='key' value='{combined_flash_key}'"))
                && resumed_review.contains("name='target' value='fixture-combined-flash'")
                && resumed_review.contains("name='voucherCode' value='FLV1K'")
                && resumed_review.contains("<dt>Harga produk</dt><dd>Rp10.000</dd><dt>Biaya admin</dt><dd>Rp2.500</dd><dt>Voucher diskon</dt><dd>FLV1K</dd><dt>Potongan</dt><dd>Rp1.000</dd><dt>Estimasi total</dt><dd><strong>Rp11.500</strong></dd>"),
                "reopening checkout changed the retained draft or repriced estimate: {resumed_review}");
            anyhow::ensure!(flash_and_voucher_counts().await? == (0, 0) && counts().await? == before,
                "closure or resumed review changed stock, voucher quota, orders, or outbox jobs");
            sqlx::query("UPDATE payment_methods SET status='inactive' WHERE id=$1")
                .bind(method).execute(&fixture.pool).await?;
            let inactive = confirm_combined_flash().await?;
            anyhow::ensure!(inactive.status() == StatusCode::BAD_REQUEST,
                "confirmation accepted a method deactivated after review: {}", inactive.status());
            let inactive = inactive.text().await?;
            anyhow::ensure!(inactive.contains(&format!("name='key' value='{combined_flash_key}'"))
                && inactive.contains("name='voucherCode' value='FLV1K'")
                && !inactive.contains("<dt>Invoice uji</dt>"),
                "inactive payment method discarded the draft or exposed an invoice");
            let inactive_key: Option<String> = sqlx::query_scalar("SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1")
                .bind(digest_guest_idempotency_key(fixture.app_state().session_token_hash_secret.as_bytes(), &combined_flash_key))
                .fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(inactive_key.is_none() && flash_and_voucher_counts().await? == (0, 0)
                && counts().await? == before,
                "inactive payment method left idempotency, stock, quota, order, or outbox state");
            sqlx::query("UPDATE payment_methods SET status='active' WHERE id=$1")
                .bind(method).execute(&fixture.pool).await?;
            sqlx::query("UPDATE payment_categories SET status='inactive' WHERE id=(SELECT category_id FROM payment_methods WHERE id=$1)")
                .bind(method).execute(&fixture.pool).await?;
            let inactive_category = confirm_combined_flash().await?;
            anyhow::ensure!(inactive_category.status() == StatusCode::BAD_REQUEST,
                "confirmation accepted an active method in an inactive category: {}", inactive_category.status());
            let inactive_category = inactive_category.text().await?;
            anyhow::ensure!(inactive_category.contains(&format!("name='key' value='{combined_flash_key}'"))
                && inactive_category.contains("name='voucherCode' value='FLV1K'")
                && !inactive_category.contains("<dt>Invoice uji</dt>"),
                "inactive payment category discarded the draft or exposed an invoice");
            let category_key: Option<String> = sqlx::query_scalar("SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1")
                .bind(digest_guest_idempotency_key(fixture.app_state().session_token_hash_secret.as_bytes(), &combined_flash_key))
                .fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(category_key.is_none(), "inactive payment category left an idempotency row: {category_key:?}");
            anyhow::ensure!(flash_and_voucher_counts().await? == (0, 0) && counts().await? == before,
                "inactive payment category consumed stock, voucher quota, or created an order/outbox job");
            sqlx::query("UPDATE payment_categories SET status='active' WHERE id=(SELECT category_id FROM payment_methods WHERE id=$1)")
                .bind(method).execute(&fixture.pool).await?;
            let now = chrono::Local::now().naive_local();
            let opens_at = (now + chrono::Duration::hours(6)).format("%H:%M").to_string();
            let closes_at = (now + chrono::Duration::hours(7)).format("%H:%M").to_string();
            sqlx::query("UPDATE payment_methods SET operational_start=$2, operational_end=$3 WHERE id=$1")
                .bind(method).bind(&opens_at).bind(&closes_at).execute(&fixture.pool).await?;
            let closed = confirm_combined_flash().await?;
            anyhow::ensure!(closed.status() == StatusCode::BAD_REQUEST,
                "confirmation accepted a method outside its operating hours: {}", closed.status());
            let closed = closed.text().await?;
            anyhow::ensure!(closed.contains(&format!("name='key' value='{combined_flash_key}'"))
                && closed.contains("name='voucherCode' value='FLV1K'") && !closed.contains("<dt>Invoice uji</dt>"),
                "closed payment window discarded the draft or exposed an invoice");
            let closed_key: Option<String> = sqlx::query_scalar("SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1")
                .bind(digest_guest_idempotency_key(fixture.app_state().session_token_hash_secret.as_bytes(), &combined_flash_key))
                .fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(closed_key.is_none(), "closed payment window left an idempotency row: {closed_key:?}");
            anyhow::ensure!(flash_and_voucher_counts().await? == (0, 0) && counts().await? == before,
                "closed payment window consumed stock, voucher quota, or created an order/outbox job");
            sqlx::query("UPDATE payment_methods SET operational_start=DEFAULT, operational_end=DEFAULT WHERE id=$1")
                .bind(method).execute(&fixture.pool).await?;
            let wallet_category: Uuid = sqlx::query_scalar(
                "INSERT INTO payment_categories(name,slug,status) VALUES('Fixture E-Wallet','fixture-wallet','active') RETURNING id",
            ).fetch_one(&fixture.pool).await?;
            let bank_category: Uuid = sqlx::query_scalar("SELECT category_id FROM payment_methods WHERE id=$1")
                .bind(method).fetch_one(&fixture.pool).await?;
            sqlx::query("UPDATE payment_methods SET category_id=$2 WHERE id=$1")
                .bind(method).bind(wallet_category).execute(&fixture.pool).await?;
            let wallet = confirm_combined_flash().await?;
            anyhow::ensure!(wallet.status() == StatusCode::BAD_REQUEST,
                "guest confirmation accepted a non-bank payment category: {}", wallet.status());
            let wallet = wallet.text().await?;
            anyhow::ensure!(wallet.contains(&format!("name='key' value='{combined_flash_key}'"))
                && wallet.contains("name='voucherCode' value='FLV1K'") && !wallet.contains("<dt>Invoice uji</dt>"),
                "non-bank rejection discarded the draft or exposed an invoice");
            let wallet_key: Option<String> = sqlx::query_scalar("SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1")
                .bind(digest_guest_idempotency_key(fixture.app_state().session_token_hash_secret.as_bytes(), &combined_flash_key))
                .fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(wallet_key.is_none(), "non-bank rejection left an idempotency row: {wallet_key:?}");
            anyhow::ensure!(flash_and_voucher_counts().await? == (0, 0) && counts().await? == before,
                "non-bank payment consumed stock, voucher quota, or changed existing orders/outbox jobs");
            sqlx::query("UPDATE payment_methods SET category_id=$2 WHERE id=$1")
                .bind(method).bind(bank_category).execute(&fixture.pool).await?;
            sqlx::query("UPDATE products SET status=false WHERE code='CHECKOUT-TEST'")
                .execute(&fixture.pool).await?;
            let inactive_product = confirm_combined_flash().await?;
            anyhow::ensure!(inactive_product.status() == StatusCode::BAD_REQUEST,
                "confirmation accepted a product deactivated after review: {}", inactive_product.status());
            let inactive_product = inactive_product.text().await?;
            anyhow::ensure!(inactive_product.contains(&format!("name='key' value='{combined_flash_key}'"))
                && inactive_product.contains("name='voucherCode' value='FLV1K'")
                && !inactive_product.contains("<dt>Invoice uji</dt>"),
                "inactive product rejection discarded the draft or exposed an invoice");
            let unavailable_key: Option<String> = sqlx::query_scalar(
                "SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1",
            ).bind(digest_guest_idempotency_key(
                fixture.app_state().session_token_hash_secret.as_bytes(), &combined_flash_key,
            )).fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(unavailable_key.is_none(), "inactive product rejection left an idempotency row: {unavailable_key:?}");
            anyhow::ensure!(flash_and_voucher_counts().await? == (0, 0) && counts().await? == before,
                "inactive product consumed stock, voucher quota, or changed existing orders/outbox jobs");
            sqlx::query("UPDATE products SET status=true WHERE code='CHECKOUT-TEST'")
                .execute(&fixture.pool).await?;
            let (category_id, operator_id): (Uuid, Uuid) = sqlx::query_as(
                "SELECT category_id,operator_id FROM products WHERE code='CHECKOUT-TEST'",
            ).fetch_one(&fixture.pool).await?;
            let type_id: Uuid = sqlx::query_scalar(
                "INSERT INTO product_types(category_id,operator_id,name,slug,status) VALUES($1,$2,'Fixture Checkout Type','fixture-checkout-type',true) RETURNING id",
            ).bind(category_id).bind(operator_id).fetch_one(&fixture.pool).await?;
            sqlx::query("UPDATE products SET product_type_id=$1 WHERE code='CHECKOUT-TEST'")
                .bind(type_id).execute(&fixture.pool).await?;
            for (label, update_status, id) in [
                ("category", "UPDATE categories SET status=$2 WHERE id=$1", category_id),
                ("operator", "UPDATE operators SET status=$2 WHERE id=$1", operator_id),
                ("product type", "UPDATE product_types SET status=$2 WHERE id=$1", type_id),
            ] {
                sqlx::query(update_status).bind(id).bind(false).execute(&fixture.pool).await?;
                let unavailable = confirm_combined_flash().await?;
                anyhow::ensure!(unavailable.status() == StatusCode::BAD_REQUEST,
                    "confirmation accepted an active product with an inactive {label}: {}", unavailable.status());
                let unavailable = unavailable.text().await?;
                anyhow::ensure!(unavailable.contains(&format!("name='key' value='{combined_flash_key}'"))
                    && unavailable.contains("name='voucherCode' value='FLV1K'")
                    && !unavailable.contains("<dt>Invoice uji</dt>"),
                    "inactive {label} rejection discarded the draft or exposed an invoice");
                let unavailable_key: Option<String> = sqlx::query_scalar(
                    "SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1",
                ).bind(digest_guest_idempotency_key(
                    fixture.app_state().session_token_hash_secret.as_bytes(), &combined_flash_key,
                )).fetch_optional(&fixture.pool).await?;
                anyhow::ensure!(unavailable_key.is_none(), "inactive {label} rejection left an idempotency row: {unavailable_key:?}");
                anyhow::ensure!(flash_and_voucher_counts().await? == (0, 0) && counts().await? == before,
                    "inactive {label} consumed stock, voucher quota, or changed existing orders/outbox jobs");
                sqlx::query(update_status).bind(id).bind(true).execute(&fixture.pool).await?;
            }
            for (setting, value, expected) in [
                ("maintenanceMode", true, StatusCode::SERVICE_UNAVAILABLE),
                ("guestCheckoutEnabled", false, StatusCode::FORBIDDEN),
            ] {
                let previous: Option<serde_json::Value> = sqlx::query_scalar("SELECT value FROM site_settings WHERE key=$1")
                    .bind(setting).fetch_optional(&fixture.pool).await?;
                let upsert = "INSERT INTO site_settings(key,value) VALUES($1,$2) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value";
                sqlx::query(upsert).bind(setting).bind(serde_json::Value::Bool(value)).execute(&fixture.pool).await?;
                let blocked = confirm_combined_flash().await?;
                anyhow::ensure!(blocked.status() == expected,
                    "{setting} should stop confirmation with {expected}, got {}", blocked.status());
                anyhow::ensure!(flash_and_voucher_counts().await? == (0, 0) && counts().await? == before,
                    "{setting} consumed stock, voucher quota, or changed existing orders/outbox jobs");
                if let Some(previous) = previous {
                    sqlx::query(upsert).bind(setting).bind(previous).execute(&fixture.pool).await?;
                } else {
                    sqlx::query("DELETE FROM site_settings WHERE key=$1").bind(setting).execute(&fixture.pool).await?;
                }
            }
            sqlx::query("UPDATE payment_methods SET min_amount=11501 WHERE id=$1")
                .bind(method).execute(&fixture.pool).await?;
            let below_limit = confirm_combined_flash().await?;
            anyhow::ensure!(below_limit.status() == StatusCode::BAD_REQUEST,
                "confirmation accepted a total below the payment minimum: {}", below_limit.status());
            let below_limit = below_limit.text().await?;
            anyhow::ensure!(below_limit.contains(&format!("name='key' value='{combined_flash_key}'"))
                && below_limit.contains("name='voucherCode' value='FLV1K'")
                && !below_limit.contains("<dt>Invoice uji</dt>"),
                "payment minimum rejection changed the retained draft or exposed an invoice");
            let stored_combined_key = digest_guest_idempotency_key(
                fixture.app_state().session_token_hash_secret.as_bytes(), &combined_flash_key,
            );
            let rejected_key: Option<String> = sqlx::query_scalar(
                "SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1",
            ).bind(&stored_combined_key).fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(rejected_key.is_none(), "payment minimum rejection left an idempotency row: {rejected_key:?}");
            anyhow::ensure!(flash_and_voucher_counts().await? == (0, 0) && counts().await? == before,
                "payment minimum rejection changed stock, quota, orders, outbox, events, or idempotency");
            sqlx::query("UPDATE payment_methods SET min_amount=DEFAULT, max_amount=11499 WHERE id=$1").bind(method).execute(&fixture.pool).await?;
            let over_limit = confirm_combined_flash().await?;
            anyhow::ensure!(over_limit.status() == StatusCode::BAD_REQUEST,
                "confirmation accepted a total above the payment limit: {}", over_limit.status());
            let over_limit = over_limit.text().await?;
            anyhow::ensure!(over_limit.contains(&format!("name='key' value='{combined_flash_key}'"))
                && over_limit.contains("name='voucherCode' value='FLV1K'")
                && !over_limit.contains("<dt>Invoice uji</dt>"),
                "payment maximum rejection changed the retained draft or exposed an invoice");
            let rejected_key: Option<String> = sqlx::query_scalar(
                "SELECT state FROM guest_checkout_idempotency WHERE idempotency_key=$1",
            ).bind(&stored_combined_key).fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(rejected_key.is_none(), "payment maximum rejection left an idempotency row: {rejected_key:?}");
            anyhow::ensure!(flash_and_voucher_counts().await? == (0, 0) && counts().await? == before,
                "payment maximum rejection changed stock, quota, orders, outbox, events, or idempotency");
            sqlx::query("UPDATE payment_methods SET min_amount=11500,max_amount=11500 WHERE id=$1").bind(method).execute(&fixture.pool).await?;
            let voucher_redeemed = || sqlx::query_scalar::<_, bool>(
                "SELECT is_redeemed FROM vouchers WHERE code='FLV1K'",
            ).fetch_one(&fixture.pool);
            let flash_capacity = || sqlx::query_scalar::<_, i64>(
                "SELECT stock FROM content_flash_products WHERE flash_sale_id=$1",
            ).bind(combined_flash_sale_id).fetch_one(&fixture.pool);
            sqlx::query("ALTER TABLE provider_outbox ADD CONSTRAINT fixture_reject_flash_outbox CHECK (false) NOT VALID")
                .execute(&fixture.pool).await?;
            let failed = confirm_combined_flash().await?;
            anyhow::ensure!(failed.status() == StatusCode::INTERNAL_SERVER_ERROR,
                "checkout did not fail when outbox rejected the write: {}", failed.status());
            let failed = failed.text().await?;
            anyhow::ensure!(failed.contains(&format!("name='key' value='{combined_flash_key}'"))
                && failed.contains("name='voucherCode' value='FLV1K'")
                && !failed.contains("<dt>Invoice uji</dt>"),
                "outbox failure exposed an invoice or discarded the retained draft");
            let failed_records: (i64, i64) = sqlx::query_as(
                "SELECT (SELECT count(*) FROM guest_transactions WHERE target='fixture-combined-flash'),
                        (SELECT count(*) FROM provider_outbox WHERE payload->>'target'='fixture-combined-flash')",
            ).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(failed_records == (0, 0),
                "outbox failure left an order or provider job for this target: {failed_records:?}");
            let failed_key: Option<(String, Option<i32>, Option<serde_json::Value>, Option<Uuid>)> = sqlx::query_as(
                "SELECT state,response_status,response_body,transaction_id FROM guest_checkout_idempotency WHERE idempotency_key=$1",
            ).bind(&stored_combined_key).fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(failed_key.is_none(), "outbox rollback left an idempotency row behind: {failed_key:?}");
            anyhow::ensure!(flash_and_voucher_counts().await? == (0, 0)
                && counts().await? == before,
                "outbox rollback changed stock, quota, orders, provider jobs, status events, or idempotency records");
            anyhow::ensure!(!voucher_redeemed().await?, "outbox rollback left FLV1K marked redeemed");
            anyhow::ensure!(flash_capacity().await? == 1, "outbox rollback changed flash stock capacity");
            sqlx::query("ALTER TABLE provider_outbox DROP CONSTRAINT fixture_reject_flash_outbox")
                .execute(&fixture.pool).await?;
            sqlx::query("ALTER TABLE guest_checkout_idempotency ADD CONSTRAINT fixture_reject_flash_completion CHECK (state <> 'completed') NOT VALID")
                .execute(&fixture.pool).await?;
            let failed = confirm_combined_flash().await?;
            anyhow::ensure!(failed.status() == StatusCode::INTERNAL_SERVER_ERROR,
                "checkout did not fail when idempotency finalization was rejected: {}", failed.status());
            let failed = failed.text().await?;
            anyhow::ensure!(failed.contains(&format!("name='key' value='{combined_flash_key}'"))
                && failed.contains("name='voucherCode' value='FLV1K'")
                && !failed.contains("<dt>Invoice uji</dt>"),
                "idempotency finalization failure exposed an invoice or discarded the retained draft");
            let failed_records: (i64, i64) = sqlx::query_as(
                "SELECT (SELECT count(*) FROM guest_transactions WHERE target='fixture-combined-flash'),
                        (SELECT count(*) FROM provider_outbox WHERE payload->>'target'='fixture-combined-flash')",
            ).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(failed_records == (0, 0),
                "idempotency finalization failure left an order or provider job for this target: {failed_records:?}");
            let failed_key: Option<(String, Option<i32>, Option<serde_json::Value>, Option<Uuid>)> = sqlx::query_as(
                "SELECT state,response_status,response_body,transaction_id FROM guest_checkout_idempotency WHERE idempotency_key=$1",
            ).bind(&stored_combined_key).fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(failed_key.is_none(), "idempotency finalization rollback left a key row behind: {failed_key:?}");
            anyhow::ensure!(flash_and_voucher_counts().await? == (0, 0)
                && counts().await? == before,
                "finalization rollback changed stock, quota, orders, provider jobs, status events, or idempotency records");
            anyhow::ensure!(!voucher_redeemed().await?, "finalization rollback left FLV1K marked redeemed");
            anyhow::ensure!(flash_capacity().await? == 1, "finalization rollback changed flash stock capacity");
            sqlx::query("ALTER TABLE guest_checkout_idempotency DROP CONSTRAINT fixture_reject_flash_completion")
                .execute(&fixture.pool).await?;
            let combined_flash_confirm = confirm_combined_flash().await?;
            anyhow::ensure!(combined_flash_confirm.status() == StatusCode::CREATED, "flash voucher confirmation failed: {}", combined_flash_confirm.status());
            let combined_flash_confirm = combined_flash_confirm.text().await?;
            anyhow::ensure!(combined_flash_confirm.contains("<dt>Harga produk</dt><dd>Rp10.000</dd>")
                && combined_flash_confirm.contains("<dt>Total</dt><dd><strong>Rp11.500</strong></dd>"),
                "flash voucher confirmation did not match the repriced total");
            let recovered_replay = confirm_combined_flash().await?;
            anyhow::ensure!(recovered_replay.status() == StatusCode::CREATED,
                "replay after flash and voucher recovery returned {}", recovered_replay.status());
            anyhow::ensure!(recovered_replay.text().await? == combined_flash_confirm,
                "replay after recovery changed the invoice or price breakdown");
            anyhow::ensure!(counts().await? == after,
                "retry and replay did not persist exactly one order, outbox job, status event, and idempotency record");
            anyhow::ensure!(flash_and_voucher_counts().await? == (1, 1),
                "retry and replay did not consume exactly one flash unit and voucher use");
            anyhow::ensure!(voucher_redeemed().await?, "successful retry did not mark the exhausted FLV1K voucher redeemed");
            anyhow::ensure!(flash_capacity().await? == 1, "retry or replay changed flash stock capacity");
            let (order_id, product_id, invoice, amount, admin_fee, total_amount, voucher_code, discount_amount, base_amount, flash_sale_id, snapshot, expired_at, payment_status, transaction_status, state, job):
                (Uuid, Uuid, String, i64, i64, i64, String, i64, i64, String, serde_json::Value, chrono::DateTime<chrono::Utc>, String, String, String, serde_json::Value) = sqlx::query_as(
                "SELECT gt.id, gt.product_id, gt.invoice_number, gt.amount, gt.admin_fee, gt.total_amount,
                        gt.discount_voucher_code, gt.discount_amount, gt.base_amount, gt.flash_sale_id, gt.snapshot, gt.expired_at,
                        gt.payment_status, gt.transaction_status, po.state, po.payload
                 FROM guest_transactions gt JOIN provider_outbox po ON po.ref_id = gt.invoice_number
                 WHERE gt.target = 'fixture-combined-flash'",
            ).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(combined_flash_confirm.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd><dt>Harga produk</dt><dd>Rp10.000</dd><dt>Biaya admin</dt><dd>Rp2.500</dd><dt>Voucher diskon</dt><dd>FLV1K</dd><dt>Potongan</dt><dd>Rp1.000</dd><dt>Total</dt><dd><strong>Rp11.500</strong></dd>", html_escape(&invoice))),
                "recovered receipt did not render the saved invoice and repriced breakdown");
            anyhow::ensure!(amount == 9_000 && admin_fee == 2_500 && total_amount == 11_500
                && voucher_code == "FLV1K" && discount_amount == 1_000 && base_amount == 10_000
                && flash_sale_id == combined_flash_sale_id.to_string()
                && snapshot == serde_json::json!({
                    "product": {"id": product_id, "code": "CHECKOUT-TEST", "name": "Checkout Product",
                        "vendorName": "", "vendorSku": "", "validation": serde_json::json!(null)},
                    "target": "fixture-combined-flash", "serverId": "",
                    "discountVoucherCode": "FLV1K", "discountAmount": 1_000, "baseAmount": 10_000,
                    "flashSaleId": flash_sale_id,
                })
                && payment_status == "waiting_payment" && transaction_status == "pending"
                && state == "pending" && job == serde_json::json!({
                "guestTransactionId": order_id, "invoiceNumber": invoice, "productId": product_id,
                "productCode": "CHECKOUT-TEST", "sku": "", "target": "fixture-combined-flash",
                "serverId": "", "amount": 9_000, "source": "guest",
            }), "recovered order changed pricing, flash identity, or state: amount={amount}, fee={admin_fee}, total={total_amount}, voucher={voucher_code}, discount={discount_amount}, base={base_amount}, flash={flash_sale_id}, snapshot={snapshot}, payment={payment_status}, transaction={transaction_status}, provider={state}, job={job}");
            let order_status_events = || sqlx::query_as::<_, (String, serde_json::Value)>(
                "SELECT status, payload FROM guest_transaction_status_events WHERE transaction_id=$1",
            ).bind(order_id).fetch_all(&fixture.pool);
            let status_events = order_status_events().await?;
            anyhow::ensure!(matches!(status_events.as_slice(), [(status, payload)]
                if status == "pending" && payload == &serde_json::json!({"source":"guest_checkout","invoiceNumber":invoice})),
                "recovered order must have one pending guest-checkout event for its own invoice: {status_events:?}");
            let completed_snapshot = || sqlx::query_as::<_, (String, String, i32, serde_json::Value)>(
                "SELECT idempotency_key,state,response_status,response_body FROM guest_checkout_idempotency WHERE transaction_id=$1",
            ).bind(order_id).fetch_one(&fixture.pool);
            let completed = completed_snapshot().await?;
            anyhow::ensure!(completed.0 == stored_combined_key
                && completed.1 == "completed" && completed.2 == 201
                && completed.3.pointer("/transaction/invoiceNumber").and_then(|v| v.as_str()) == Some(invoice.as_str()),
                "retry did not complete the original hashed key with its saved invoice: {completed:?}");
            let payment = &completed.3["paymentInfo"];
            anyhow::ensure!(payment["amount"].as_i64() == Some(9_000)
                && payment["baseAmount"].as_i64() == Some(10_000)
                && payment["discountVoucherCode"] == "FLV1K"
                && payment["discountAmount"].as_i64() == Some(1_000)
                && payment["adminFee"].as_i64() == Some(2_500)
                && payment["uniqueCode"].as_i64() == Some(0)
                && payment["totalAmount"].as_i64() == Some(11_500)
                && payment["expiredAt"].as_str().and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok()).is_some_and(|value| (value.with_timezone(&chrono::Utc) - expired_at).num_microseconds().is_some_and(|micros| micros.abs() <= 1))
                && payment["bankName"] == "Fixture Transfer"
                && payment["accountNumber"] == "" && payment["accountName"] == ""
                && combined_flash_confirm.contains(&format!("<dt>Total</dt><dd><strong>Rp11.500</strong></dd><dt>Batas pembayaran</dt><dd><time datetime='{}'>", payment["expiredAt"].as_str().unwrap_or_default()))
                && combined_flash_confirm.contains(&format!("</time></dd></dl><p>Menunggu pembayaran (simulasi). Jangan transfer uang.</p><p><a href='{}'>Cek status invoice uji</a></p>", checkout_lookup_href(&invoice)))
                && !combined_flash_confirm.contains("<dt>Kode unik</dt>"),
                "recovered receipt changed the deadline, lookup link, or zero unique code: {combined_flash_confirm}");
            let lookup_recovered = || client.post(&lookup_url)
                .header("host", "127.0.0.1:19012")
                .header("origin", "http://127.0.0.1:19012")
                .header("referer", "http://127.0.0.1:19012/check-transaction")
                .form(&[("invoiceNumber", invoice.as_str()), ("whatsapp", phone)])
                .send();
            let recovered_lookup = lookup_recovered().await?;
            anyhow::ensure!(recovered_lookup.status() == StatusCode::OK,
                "recovered invoice lookup returned {}", recovered_lookup.status());
            let recovered_lookup = recovered_lookup.text().await?;
            anyhow::ensure!(recovered_lookup.contains(&format!(
                "<dt>Invoice uji</dt><dd>{}</dd><dt>Harga produk</dt><dd>Rp10.000</dd><dt>Biaya admin</dt><dd>Rp2.500</dd><dt>Voucher diskon</dt><dd>FLV1K</dd><dt>Potongan</dt><dd>Rp1.000</dd><dt>Total</dt><dd><strong>Rp11.500</strong></dd><dt>Status pembayaran</dt><dd>Menunggu pembayaran</dd><dt>Status pesanan</dt><dd>Menunggu proses</dd><dt>Batas pembayaran</dt><dd><time datetime='{}'>",
                html_escape(&invoice), expired_at.to_rfc3339()))
                && recovered_lookup.contains(&format!("</time></dd></dl><p>Simulasi. Jangan transfer uang.</p><p><a href='{}'>Cek ulang invoice ini</a></p>", checkout_lookup_href(&invoice)))
                && !recovered_lookup.contains("<dt>Kode unik</dt>")
                && !recovered_lookup.contains("Batas pembayaran invoice ini sudah lewat")
                && recovered_lookup.contains("<a href='/checkout'>Kembali ke checkout uji</a>"),
                "lookup changed the saved invoice sequence or payment state");
            for (setting, value, expected) in [
                ("maintenanceMode", true, StatusCode::SERVICE_UNAVAILABLE),
                ("guestCheckoutEnabled", false, StatusCode::FORBIDDEN),
            ] {
                let previous: Option<serde_json::Value> = sqlx::query_scalar("SELECT value FROM site_settings WHERE key=$1")
                    .bind(setting).fetch_optional(&fixture.pool).await?;
                let upsert = "INSERT INTO site_settings(key,value) VALUES($1,$2) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value";
                sqlx::query(upsert).bind(setting).bind(serde_json::Value::Bool(value)).execute(&fixture.pool).await?;
                let blocked = confirm_combined_flash().await?;
                anyhow::ensure!(blocked.status() == expected,
                    "{setting} should stop confirmation replay with {expected}, got {}", blocked.status());
                let lookup = lookup_recovered().await?;
                anyhow::ensure!(lookup.status() == StatusCode::OK && lookup.text().await? == recovered_lookup,
                    "{setting} blocked or changed the existing invoice lookup");
                if let Some(previous) = previous {
                    sqlx::query(upsert).bind(setting).bind(previous).execute(&fixture.pool).await?;
                } else {
                    sqlx::query("DELETE FROM site_settings WHERE key=$1").bind(setting).execute(&fixture.pool).await?;
                }
            }
            sqlx::query("UPDATE payment_methods SET admin_fee=$2,min_amount=DEFAULT,max_amount=DEFAULT WHERE id=$1")
                .bind(method).bind(CHECKOUT_FIXTURE_ADMIN_FEE as f64).execute(&fixture.pool).await?;
            let replay = confirm_combined_flash().await?;
            anyhow::ensure!(replay.status() == StatusCode::CREATED && replay.text().await? == combined_flash_confirm,
                "reopening checkout after the fee reset did not return the saved confirmation receipt");
            let lookup_after_reset = lookup_recovered().await?;
            anyhow::ensure!(lookup_after_reset.status() == StatusCode::OK
                && lookup_after_reset.text().await? == recovered_lookup,
                "resetting payment fees changed the saved flash-and-voucher invoice");
            let provider_after_reset: (String, serde_json::Value) = sqlx::query_as(
                "SELECT state,payload FROM provider_outbox WHERE ref_id=$1",
            ).bind(&invoice).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(provider_after_reset == (state, job),
                "checkout gates, fee reset, or replay changed the saved provider job: {provider_after_reset:?}");
            anyhow::ensure!(completed_snapshot().await? == completed,
                "checkout gates, fee reset, or replay changed the saved idempotency snapshot");
            anyhow::ensure!(order_status_events().await? == status_events,
                "checkout gates, fee reset, or replay changed the recovered order's status history");
            let order_after_reset: (i64, i64, i64, String, i64, i64, String, serde_json::Value,
                String, String, chrono::DateTime<chrono::Utc>) = sqlx::query_as(
                "SELECT amount, admin_fee, total_amount, discount_voucher_code, discount_amount, base_amount,
                        flash_sale_id, snapshot, payment_status, transaction_status, expired_at
                 FROM guest_transactions WHERE id=$1 AND invoice_number=$2",
            ).bind(order_id).bind(&invoice).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(order_after_reset == (amount, admin_fee, total_amount, voucher_code, discount_amount,
                base_amount, flash_sale_id, snapshot, payment_status, transaction_status, expired_at),
                "checkout gates, fee reset, or replay changed the saved order pricing, reservation, status, or deadline");
            anyhow::ensure!(flash_and_voucher_counts().await? == (1, 1) && counts().await? == after,
                "checkout gates or invoice recovery changed stock, quota, or checkout records");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_checks_voucher_minimum_against_flash_price() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, method, address, client| {
            let minimum_flash_id = seed_single_unit_flash(&fixture.pool).await?;
            sqlx::query("UPDATE payment_methods SET admin_percent=10 WHERE id=$1")
                .bind(method).execute(&fixture.pool).await?;
            sqlx::query("INSERT INTO vouchers(code,kind,discount_type,discount_value,max_uses,min_purchase) VALUES('MIN10K5','discount','fixed',500,1,10500)").execute(&fixture.pool).await?;
            let minimum_key = Uuid::new_v4().to_string();
            let url = format!("http://{address}/checkout");
            let submit_minimum = |action| checkout_preview_form(
                &client, &url, &minimum_key, "fixture-flash-minimum", "081234567890", "MIN10K5", action,
            ).send();
            let counts_before = checkout_record_totals(&fixture.pool).await?;
            let minimum = submit_minimum("review").await?;
            anyhow::ensure!(minimum.status() == StatusCode::BAD_REQUEST, "voucher minimum purchase incorrectly passed against the flash price");
            let minimum = minimum.text().await?;
            anyhow::ensure!(minimum.contains("Belum memenuhi minimum belanja voucher")
                && minimum.contains(&format!("name='key' value='{minimum_key}'"))
                && minimum.contains("name='target' value='fixture-flash-minimum'")
                && minimum.contains("name='voucherCode' value='MIN10K5'")
                && minimum.contains("<dt>Harga produk</dt><dd>Rp10.000</dd><dt>Biaya admin</dt><dd>Rp2.500</dd><dt>Estimasi total tanpa voucher</dt><dd><strong>Rp12.500</strong></dd>")
                && !minimum.contains("<dt>Voucher diskon</dt>") && !minimum.contains("<dt>Potongan</dt>"),
                "minimum purchase review changed the retained voucher or no-voucher estimate: {minimum}");
            for action in ["review", "confirm"] {
                if action == "confirm" {
                    let rejected = submit_minimum(action).await?;
                    anyhow::ensure!(rejected.status() == StatusCode::BAD_REQUEST, "confirmation accepted a voucher below its minimum: {}", rejected.status());
                    let rejected = rejected.text().await?;
                    anyhow::ensure!(rejected.contains("Checkout tidak berhasil. Periksa isian; jika hasil sebelumnya belum pasti, coba lagi dengan isian yang sama.")
                        && rejected.contains(&format!("name='key' value='{minimum_key}'"))
                        && rejected.contains("name='voucherCode' value='MIN10K5'")
                        && rejected.contains("<dt>Estimasi total</dt><dd><strong>Rp12.500</strong></dd>") && !rejected.contains("<dt>Potongan</dt>"),
                        "minimum confirmation mismatch: {}", rejected.split("<h2>Ringkasan pesanan uji</h2>").nth(1).unwrap_or(&rejected));
                }
                let minimum_stock: (i64, i64) = sqlx::query_as("SELECT stock,sold_count FROM content_flash_products WHERE flash_sale_id=$1").bind(minimum_flash_id).fetch_one(&fixture.pool).await?;
                let minimum_uses: i64 = sqlx::query_scalar("SELECT used_count FROM vouchers WHERE code='MIN10K5'").fetch_one(&fixture.pool).await?;
                anyhow::ensure!(minimum_stock == (1, 0) && minimum_uses == 0
                    && checkout_record_totals(&fixture.pool).await? == counts_before,
                    "rejected voucher {action} changed flash stock, quota, or checkout records");
            }
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_reprices_after_flash_sellout() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, method, address, client| {
            seed_single_unit_flash(&fixture.pool).await?;
            let counts = || checkout_record_totals(&fixture.pool);
            let (orders, jobs, events, keys) = counts().await?;
            let expected = (orders + 2, jobs + 2, events + 2, keys + 2);
            let url = format!("http://{address}/checkout");
            let reviewed_key = Uuid::new_v4().to_string();
            let form = |action| checkout_preview_form(
                &client, &url, &reviewed_key, "fixture-reviewed-stock-race", "081234567890", "", action,
            ).send();
            let reviewed = form("review").await?;
            anyhow::ensure!(reviewed.status() == StatusCode::OK, "stock-race review failed: {}", reviewed.status());
            let reviewed = reviewed.text().await?;
            anyhow::ensure!(reviewed.contains("Harga flash sale diperiksa kembali saat pesanan dibuat; estimasi dapat berubah jika stok habis.")
                && reviewed.contains("<dt>Harga produk</dt><dd>Rp10.000</dd><dt>Biaya admin</dt><dd>Rp1.500</dd>")
                && reviewed.contains("<dt>Estimasi total</dt><dd><strong>Rp11.500</strong></dd>"),
                "stock-race review changed the flash warning or estimate: {reviewed}");
            let competitor = submit_flash_checkout(fixture, method, Uuid::new_v4().to_string(), "fixture-stock-race-winner".into()).await?;
            anyhow::ensure!(competitor.0 == StatusCode::CREATED, "competing checkout failed: {}", competitor.0);
            let changed_confirm = form("confirm").await?;
            anyhow::ensure!(changed_confirm.status() == StatusCode::CREATED, "confirmation after flash sellout failed: {}", changed_confirm.status());
            let changed_confirm = changed_confirm.text().await?;
            anyhow::ensure!(changed_confirm.contains("<dt>Harga produk</dt><dd>Rp12.000</dd><dt>Biaya admin</dt><dd>Rp1.500</dd>")
                && changed_confirm.contains("<dt>Total</dt><dd><strong>Rp13.500</strong></dd>")
                && !changed_confirm.contains("Rp10.000"),
                "confirmation after flash sellout kept the stale flash estimate: {changed_confirm}");
            let raced_flash: Option<String> = sqlx::query_scalar("SELECT flash_sale_id FROM guest_transactions WHERE target='fixture-reviewed-stock-race'").fetch_one(&fixture.pool).await?;
            anyhow::ensure!(raced_flash.is_none(), "sold-out flash sale was recorded on repriced confirmation: {raced_flash:?}");
            anyhow::ensure!(counts().await? == expected, "flash sellout must create exactly two checkout records of each kind");
            let replay = form("confirm").await?;
            anyhow::ensure!(replay.status() == StatusCode::CREATED && replay.text().await? == changed_confirm,
                "replay after flash repricing changed the saved Rp13.500 receipt");
            let raced_flash_after_replay: Option<String> = sqlx::query_scalar("SELECT flash_sale_id FROM guest_transactions WHERE target='fixture-reviewed-stock-race'").fetch_one(&fixture.pool).await?;
            anyhow::ensure!(raced_flash_after_replay.is_none() && counts().await? == expected,
                "replay after flash repricing changed the reservation or checkout record counts");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_recalculates_percentage_voucher_after_flash_sellout(
) -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, method, address, client| {
            seed_single_unit_flash(&fixture.pool).await?;
            sqlx::query("INSERT INTO vouchers(code,kind,discount_type,discount_value,max_uses,min_purchase) VALUES('RACE1K','discount','percentage',10,1,0)").execute(&fixture.pool).await?;
            let counts = || checkout_record_totals(&fixture.pool);
            let (orders, jobs, events, keys) = counts().await?;
            let expected = (orders + 2, jobs + 2, events + 2, keys + 2);
            let url = format!("http://{address}/checkout");
            let lookup_url = format!("http://{address}/check-transaction");
            let voucher_race_key = Uuid::new_v4().to_string();
            let voucher_race_form = |action| checkout_preview_form(
                &client, &url, &voucher_race_key, "fixture-voucher-stock-race", "081234567890", "RACE1K", action,
            ).send();
            let voucher_race_review = voucher_race_form("review").await?;
            anyhow::ensure!(voucher_race_review.status() == StatusCode::OK, "voucher flash-race review failed: {}", voucher_race_review.status());
            let voucher_race_review = voucher_race_review.text().await?;
            anyhow::ensure!(voucher_race_review.contains("<dd>Rp10.000</dd>") && voucher_race_review.contains("<dd>Rp1.000</dd>") && voucher_race_review.contains("<strong>Rp10.500</strong>"), "voucher flash-race review showed incorrect estimate");
            let voucher_competitor = submit_flash_checkout(fixture, method, Uuid::new_v4().to_string(), "fixture-voucher-stock-winner".into()).await?;
            anyhow::ensure!(voucher_competitor.0 == StatusCode::CREATED, "voucher flash-race competitor failed: {}", voucher_competitor.0);
            let voucher_race_confirm = voucher_race_form("confirm").await?;
            anyhow::ensure!(voucher_race_confirm.status() == StatusCode::CREATED, "voucher flash-race confirmation failed: {}", voucher_race_confirm.status());
            let voucher_race_confirm = voucher_race_confirm.text().await?;
            anyhow::ensure!(voucher_race_confirm.contains("<dt>Harga produk</dt><dd>Rp12.000</dd>")
                && voucher_race_confirm.contains("<dt>Voucher diskon</dt><dd>RACE1K</dd>")
                && voucher_race_confirm.contains("<dt>Potongan</dt><dd>Rp1.200</dd>")
                && voucher_race_confirm.contains("<dt>Total</dt><dd><strong>Rp12.300</strong></dd>"),
                "confirmation did not recalculate the percentage voucher on the normal price");
            let (invoice, flash_sale_id): (String, Option<String>) = sqlx::query_as(
                "SELECT invoice_number, flash_sale_id FROM guest_transactions WHERE target='fixture-voucher-stock-race'",
            ).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(flash_sale_id.is_none(), "repriced voucher order retained a flash reservation");
            anyhow::ensure!(counts().await? == expected, "voucher flash sellout must create exactly two checkout records of each kind");
            let lookup = client.post(&lookup_url)
                .header("host", "127.0.0.1:19012")
                .header("origin", "http://127.0.0.1:19012")
                .header("referer", "http://127.0.0.1:19012/check-transaction")
                .form(&[("invoiceNumber", invoice.as_str()), ("whatsapp", "081234567890")])
                .send().await?;
            anyhow::ensure!(lookup.status() == StatusCode::OK, "repriced invoice lookup returned {}", lookup.status());
            let lookup = lookup.text().await?;
            anyhow::ensure!(lookup.contains("<dt>Harga produk</dt><dd>Rp12.000</dd>")
                && lookup.contains("<dt>Voucher diskon</dt><dd>RACE1K</dd>")
                && lookup.contains("<dt>Potongan</dt><dd>Rp1.200</dd>")
                && lookup.contains("<dt>Biaya admin</dt><dd>Rp1.500</dd>")
                && lookup.contains("<dt>Total</dt><dd><strong>Rp12.300</strong></dd>"),
                "invoice lookup did not show the saved post-sellout price breakdown");
            anyhow::ensure!(counts().await? == expected, "repriced invoice lookup changed checkout record counts");
            let provider_amount: i64 = sqlx::query_scalar(
                "SELECT (payload->>'amount')::bigint FROM provider_outbox WHERE ref_id=$1",
            ).bind(&invoice).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(provider_amount == 10_800,
                "provider job did not use the repriced product amount after voucher: {provider_amount}");
            let replay = voucher_race_form("confirm").await?;
            anyhow::ensure!(replay.status() == StatusCode::CREATED && replay.text().await? == voucher_race_confirm,
                "replay after stock sellout did not return the original repriced voucher receipt");
            let voucher_uses: i64 = sqlx::query_scalar("SELECT used_count FROM vouchers WHERE code='RACE1K'").fetch_one(&fixture.pool).await?;
            anyhow::ensure!(voucher_uses == 1, "voucher flash-race confirmation and replay consumed {voucher_uses} uses");
            anyhow::ensure!(counts().await? == expected, "voucher flash-race replay changed checkout record counts");
            Ok(())
    }).await
}

async fn seed_single_unit_flash(pool: &sqlx::PgPool) -> sqlx::Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO content_flash_sales(id,name,start_date,end_date,is_active) VALUES($1,'Fixture Single-Unit Flash',now()-interval '1 hour',now()+interval '1 hour',true)")
        .bind(id).execute(pool).await?;
    sqlx::query("INSERT INTO content_flash_products(flash_sale_id,product_id,discount_type,discount_value,stock) SELECT $1,id,'fixed',2000,1 FROM products WHERE code='CHECKOUT-TEST'")
        .bind(id).execute(pool).await?;
    Ok(id)
}

async fn submit_flash_checkout(
    fixture: &Fixture,
    method: Uuid,
    key: String,
    target: String,
) -> anyhow::Result<(StatusCode, axum::body::Bytes)> {
    let response =
        submit_guest_checkout_fixture(fixture, method, &key, target, Some(true), None).await;
    let status = response.status();
    anyhow::ensure!(
        status != StatusCode::SERVICE_UNAVAILABLE,
        "fixture checkout entered maintenance mode"
    );
    Ok((
        status,
        axum::body::to_bytes(response.into_body(), 65536).await?,
    ))
}

fn checkout_preview_form(
    client: &reqwest::Client,
    url: &str,
    key: &str,
    target: &str,
    whatsapp: &str,
    code: &str,
    action: &str,
) -> reqwest::RequestBuilder {
    client
        .post(url)
        .header("host", "127.0.0.1:19012")
        .header("origin", "http://127.0.0.1:19012")
        .header("referer", "http://127.0.0.1:19012/checkout")
        .form(&[
            ("key", key),
            ("target", target),
            ("whatsapp", whatsapp),
            ("voucherCode", code),
            ("action", action),
        ])
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_allocates_last_flash_unit_once() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, _, address, client| {
            let url = format!("http://{address}/checkout");
            let confirm = |key: &str, target: &str|
                checkout_preview_form(&client, &url, key, target, "081234567890", "", "confirm").send();
            let simultaneous_flash_id = Uuid::new_v4();
            sqlx::query("INSERT INTO content_flash_sales(id,name,start_date,end_date,is_active) VALUES($1,'Fixture Concurrent Flash',now()-interval '1 hour',now()+interval '1 hour',true)")
                .bind(simultaneous_flash_id).execute(&fixture.pool).await?;
            sqlx::query("INSERT INTO content_flash_products(flash_sale_id,product_id,discount_type,discount_value,stock) SELECT $1,id,'fixed',2000,1 FROM products WHERE code='CHECKOUT-TEST'")
                .bind(simultaneous_flash_id).execute(&fixture.pool).await?;
            let left_key = Uuid::new_v4().to_string();
            let right_key = Uuid::new_v4().to_string();
            let (orders_before, jobs_before, events_before, keys_before) =
                checkout_record_totals(&fixture.pool).await?;
            let (left, right) = tokio::join!(
                confirm(&left_key, "fixture-concurrent-flash-left"),
                confirm(&right_key, "fixture-concurrent-flash-right"),
            );
            let (left, right) = (left?, right?);
            anyhow::ensure!(left.status() == StatusCode::CREATED && right.status() == StatusCode::CREATED,
                "concurrent flash checkouts did not both create an order");
            let receipts = [left.text().await?, right.text().await?];
            let orders: Vec<(i64, i64, Option<String>, i64, String, String)> = sqlx::query_as(
                "SELECT gt.amount, gt.total_amount, gt.flash_sale_id, (po.payload->>'amount')::bigint, gt.invoice_number, gt.target
                 FROM guest_transactions gt JOIN provider_outbox po ON po.ref_id = gt.invoice_number
                 WHERE gt.target IN ('fixture-concurrent-flash-left','fixture-concurrent-flash-right') ORDER BY gt.amount",
            ).fetch_all(&fixture.pool).await?;
            let flash_id = simultaneous_flash_id.to_string();
            anyhow::ensure!(matches!(orders.as_slice(), [(10_000, 11_500, Some(id), 10_000, _, _), (12_000, 13_500, None, 12_000, _, _)] if id == &flash_id),
                "concurrent checkouts did not persist one flash order and one normal-price order with matching provider amounts: {orders:?}");
            for ((_, _, _, _, invoice, target), total) in orders.iter().zip(["11.500", "13.500"]) {
                let receipt = &receipts[usize::from(target == "fixture-concurrent-flash-right")];
                anyhow::ensure!(receipt.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd>", html_escape(invoice)))
                    && receipt.contains(&format!("<dt>Total</dt><dd><strong>Rp{total}</strong></dd>")),
                    "concurrent checkout receipt for {target} did not match invoice {invoice} and total Rp{total}");
            }
            let sold: i64 = sqlx::query_scalar("SELECT sold_count FROM content_flash_products WHERE flash_sale_id=$1")
                .bind(simultaneous_flash_id).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(sold == 1, "concurrent checkouts consumed {sold} flash units instead of one");
            let totals = checkout_record_totals(&fixture.pool).await?;
            anyhow::ensure!(totals == (orders_before + 2, jobs_before + 2, events_before + 2, keys_before + 2),
                "concurrent flash checkouts did not create exactly two orders, outbox jobs, status events, and idempotency records: {totals:?}");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_recovers_from_single_use_voucher_contention() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, _, address, client| {
            let url = format!("http://{address}/checkout");
            let lookup_url = format!("http://{address}/check-transaction");
            let phone = "081234567890";
            let voucher_flash_id = Uuid::new_v4();
            sqlx::query("INSERT INTO content_flash_sales(id,name,start_date,end_date,is_active) VALUES($1,'Fixture Voucher Contention Flash',now()-interval '1 hour',now()+interval '1 hour',true)")
                .bind(voucher_flash_id).execute(&fixture.pool).await?;
            sqlx::query("INSERT INTO content_flash_products(flash_sale_id,product_id,discount_type,discount_value,stock) SELECT $1,id,'fixed',500,2 FROM products WHERE code='CHECKOUT-TEST'")
                .bind(voucher_flash_id).execute(&fixture.pool).await?;
            sqlx::query("INSERT INTO vouchers(code,kind,discount_type,discount_value,max_uses,min_purchase) VALUES('CONCURRENT3K','discount','fixed',3000,1,0)")
                .execute(&fixture.pool).await?;
            let confirm_voucher = |key: &str, target: &str, code: &str|
                checkout_preview_form(&client, &url, key, target, phone, code, "confirm").send();
            let left_key = Uuid::new_v4().to_string();
            let right_key = Uuid::new_v4().to_string();
            let counts = || checkout_record_totals(&fixture.pool);
            let (order_count, job_count, event_count, key_count) = counts().await?;
            let after_winner = (order_count + 1, job_count + 1, event_count + 1, key_count + 1);
            let after_retry = (order_count + 2, job_count + 2, event_count + 2, key_count + 2);
            let (left, right) = tokio::join!(
                confirm_voucher(&left_key, "fixture-concurrent-voucher-left", "CONCURRENT3K"),
                confirm_voucher(&right_key, "fixture-concurrent-voucher-right", "CONCURRENT3K"),
            );
            let (left, right) = (left?, right?);
            let left_status = left.status();
            let mut statuses = [left_status, right.status()];
            statuses.sort_unstable();
            anyhow::ensure!(statuses == [StatusCode::CREATED, StatusCode::BAD_REQUEST],
                "single-use voucher did not admit exactly one confirmation: {statuses:?}");
            let (winner_key, winner_target, winner, rejected_key, rejected_target, rejected) =
                if left_status == StatusCode::CREATED {
                    (&left_key, "fixture-concurrent-voucher-left", left, &right_key, "fixture-concurrent-voucher-right", right)
                } else {
                    (&right_key, "fixture-concurrent-voucher-right", right, &left_key, "fixture-concurrent-voucher-left", left)
                };
            let orders: Vec<(String, i64, i64, Option<String>, String, i64)> = sqlx::query_as(
                "SELECT gt.target, gt.amount, gt.total_amount, gt.discount_voucher_code, gt.invoice_number,
                        (po.payload->>'amount')::bigint
                 FROM guest_transactions gt JOIN provider_outbox po ON po.ref_id = gt.invoice_number
                 WHERE gt.target IN ('fixture-concurrent-voucher-left','fixture-concurrent-voucher-right')",
            ).fetch_all(&fixture.pool).await?;
            anyhow::ensure!(matches!(orders.as_slice(), [(target, 8_500, 10_000, Some(code), _, 8_500)]
                if target == winner_target && code == "CONCURRENT3K"),
                "unexpected order or provider amount for the contended voucher: {orders:?}");
            let invoice = &orders[0].4;
            let receipt = winner.text().await?;
            anyhow::ensure!(receipt.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd>", html_escape(invoice)))
                && receipt.contains("<dt>Voucher diskon</dt><dd>CONCURRENT3K</dd>")
                && receipt.contains("<dt>Potongan</dt><dd>Rp3.000</dd>")
                && receipt.contains("<dt>Total</dt><dd><strong>Rp10.000</strong></dd>"),
                "voucher winner receipt did not match its invoice and saved discount");
            let uses: i64 = sqlx::query_scalar("SELECT used_count FROM vouchers WHERE code='CONCURRENT3K'")
                .fetch_one(&fixture.pool).await?;
            anyhow::ensure!(uses == 1 && counts().await? == after_winner,
                "voucher contention must consume one use and create one order, outbox job, status event, and idempotency record");
            let sold: i64 = sqlx::query_scalar("SELECT sold_count FROM content_flash_products WHERE flash_sale_id=$1")
                .bind(voucher_flash_id).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(sold == 1, "the rejected voucher confirmation did not release its flash unit: sold={sold}");

            let rejected = rejected.text().await?;
            anyhow::ensure!(rejected.contains("Kuota voucher diskon sudah habis")
                && rejected.contains("Hapus kode voucher") && rejected.contains("value='CONCURRENT3K'")
                && rejected.contains(&format!("name='key' value='{rejected_key}'")),
                "voucher rejection did not explain how to retry on the same key");
            let stored_rejected_key = digest_guest_idempotency_key(
                fixture.app_state().session_token_hash_secret.as_bytes(), rejected_key,
            );
            let rejected_checkout_exists = || sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM guest_checkout_idempotency WHERE idempotency_key=$1)",
            ).bind(&stored_rejected_key).fetch_one(&fixture.pool);
            anyhow::ensure!(!rejected_checkout_exists().await?,
                "exhausted voucher rejection left an idempotency row for the losing key");
            let revised_review = checkout_preview_form(&client, &url, rejected_key, rejected_target, phone, "", "review").send().await?;
            anyhow::ensure!(revised_review.status() == StatusCode::OK,
                "review without the exhausted voucher returned {}", revised_review.status());
            let revised_review = revised_review.text().await?;
            anyhow::ensure!(revised_review.contains("<dt>Estimasi total</dt><dd><strong>Rp13.000</strong></dd>")
                && !revised_review.contains("<dt>Voucher diskon</dt>")
                && revised_review.contains(&format!("name='key' value='{rejected_key}'")),
                "re-review did not quote the remaining flash unit on the original key");
            anyhow::ensure!(counts().await? == after_winner, "re-review changed checkout record counts");
            anyhow::ensure!(!rejected_checkout_exists().await?,
                "re-review without the exhausted voucher created an idempotency row");
            let retry = confirm_voucher(rejected_key, rejected_target, "").await?;
            anyhow::ensure!(retry.status() == StatusCode::CREATED,
                "retry without the exhausted voucher returned {}", retry.status());
            let retry = retry.text().await?;
            anyhow::ensure!(retry.contains("<dt>Total</dt><dd><strong>Rp13.000</strong></dd>")
                && !retry.contains("<dt>Voucher diskon</dt>"),
                "retry without a voucher did not use the remaining flash unit");
            anyhow::ensure!(counts().await? == after_retry,
                "retry must create one additional order, outbox job, status event, and idempotency record");
            let stale = confirm_voucher(rejected_key, rejected_target, "CONCURRENT3K").await?;
            anyhow::ensure!(stale.status() == StatusCode::CONFLICT,
                "resubmitting the old voucher payload on the completed key returned {}", stale.status());
            let stale = stale.text().await?;
            anyhow::ensure!(counts().await? == after_retry, "stale voucher conflict changed checkout record counts");
            let replay = confirm_voucher(rejected_key, rejected_target, "").await?;
            anyhow::ensure!(replay.status() == StatusCode::CREATED && replay.text().await? == retry,
                "replay after voucher removal did not return the original flash-price receipt");
            anyhow::ensure!(counts().await? == after_retry,
                "voucher-free replay changed order, outbox, status event, or idempotency counts");
            let winner_replay = confirm_voucher(winner_key, winner_target, "CONCURRENT3K").await?;
            anyhow::ensure!(winner_replay.status() == StatusCode::CREATED && winner_replay.text().await? == receipt,
                "winning confirmation replay changed after the voucher-free retry exhausted flash stock");
            anyhow::ensure!(counts().await? == after_retry,
                "winning voucher replay changed order, outbox, status event, or idempotency counts");
            let contention_orders = || sqlx::query_as::<_, (String, String, i64, Option<String>, Option<String>, i64)>(
                "SELECT gt.target, gt.invoice_number, gt.total_amount, gt.discount_voucher_code,
                        gt.snapshot->>'flashSaleId', (po.payload->>'amount')::bigint
                 FROM guest_transactions gt JOIN provider_outbox po ON po.ref_id = gt.invoice_number
                 WHERE gt.target IN ('fixture-concurrent-voucher-left','fixture-concurrent-voucher-right')
                 ORDER BY gt.total_amount",
            ).fetch_all(&fixture.pool);
            let orders = contention_orders().await?;
            let voucher_flash_id_text = voucher_flash_id.to_string();
            anyhow::ensure!(matches!(orders.as_slice(), [
                (first_target, first_invoice, 10_000, Some(code), Some(first_flash), 8_500),
                (retry_target, retry_invoice, 13_000, None, Some(retry_flash), 11_500),
            ] if first_target == winner_target && first_invoice == invoice && code == "CONCURRENT3K"
                && retry_target == rejected_target && retry_invoice != invoice
                && first_flash == &voucher_flash_id_text && retry_flash == &voucher_flash_id_text
                && retry.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd>", html_escape(retry_invoice)))),
                "voucher recovery did not preserve winner invoice, distinct retry invoice, and provider amounts: {orders:?}");
            anyhow::ensure!(!stale.contains("<dt>Invoice uji</dt>") && !stale.contains("<dt>Total</dt>")
                && orders.iter().all(|(_, invoice, ..)| !stale.contains(invoice) && !stale.contains(&html_escape(invoice))),
                "old voucher conflict disclosed a saved invoice or receipt");
            let retry_checkout: Option<(String, i64, Option<String>, serde_json::Value)> = sqlx::query_as(
                "SELECT gt.invoice_number, gt.total_amount, gt.discount_voucher_code, i.response_body
                 FROM guest_checkout_idempotency i JOIN guest_transactions gt ON gt.id=i.transaction_id
                 WHERE i.idempotency_key=$1 AND i.state='completed' AND i.response_status=201 AND gt.target=$2",
            ).bind(&stored_rejected_key).bind(rejected_target).fetch_optional(&fixture.pool).await?;
            anyhow::ensure!(matches!(retry_checkout.as_ref(), Some((retry_invoice, 13_000, None, body))
                if retry_invoice == &orders[1].1
                    && body["transaction"]["invoiceNumber"] == retry_invoice.as_str()
                    && body["paymentInfo"]["amount"] == 11_500
                    && body["paymentInfo"]["adminFee"] == 1_500
                    && body["paymentInfo"]["totalAmount"] == 13_000
                    && body["paymentInfo"].get("discountVoucherCode").is_none()
                    && body["paymentInfo"].get("discountAmount").is_none()),
                "original key did not save the new voucher-free invoice and payment breakdown: {retry_checkout:?}");
            let retry_invoice = &orders[1].1;
            let lookup_contention_invoice = |invoice_number: &str| client.post(&lookup_url)
                .header("host", "127.0.0.1:19012")
                .header("origin", "http://127.0.0.1:19012")
                .header("referer", "http://127.0.0.1:19012/check-transaction")
                .form(&[("invoiceNumber", invoice_number), ("whatsapp", phone)])
                .send();
            let retry_lookup = lookup_contention_invoice(retry_invoice).await?;
            anyhow::ensure!(retry_lookup.status() == StatusCode::OK,
                "voucher-free invoice lookup returned {}", retry_lookup.status());
            let retry_lookup = retry_lookup.text().await?;
            anyhow::ensure!(retry_lookup.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd>", html_escape(retry_invoice)))
                && retry_lookup.contains("<dt>Harga produk</dt><dd>Rp11.500</dd>")
                && retry_lookup.contains("<dt>Biaya admin</dt><dd>Rp1.500</dd>")
                && retry_lookup.contains("<dt>Total</dt><dd><strong>Rp13.000</strong></dd>")
                && !retry_lookup.contains("<dt>Voucher diskon</dt>") && !retry_lookup.contains("<dt>Potongan</dt>"),
                "voucher-free invoice lookup did not preserve its saved price breakdown");
            let winner_lookup = lookup_contention_invoice(invoice).await?;
            anyhow::ensure!(winner_lookup.status() == StatusCode::OK,
                "winning voucher invoice lookup returned {}", winner_lookup.status());
            let winner_lookup = winner_lookup.text().await?;
            anyhow::ensure!(winner_lookup.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd>", html_escape(invoice)))
                && winner_lookup.contains("<dt>Harga produk</dt><dd>Rp11.500</dd>")
                && winner_lookup.contains("<dt>Biaya admin</dt><dd>Rp1.500</dd>")
                && winner_lookup.contains("<dt>Voucher diskon</dt><dd>CONCURRENT3K</dd>")
                && winner_lookup.contains("<dt>Potongan</dt><dd>Rp3.000</dd>")
                && winner_lookup.contains("<dt>Total</dt><dd><strong>Rp10.000</strong></dd>"),
                "winning invoice lookup lost its saved voucher breakdown after the voucher-free retry");
            anyhow::ensure!(counts().await? == after_retry,
                "invoice lookups changed order, outbox, status event, or idempotency counts");
            anyhow::ensure!(contention_orders().await? == orders,
                "invoice lookups changed a saved order or provider amount");
            let uses: i64 = sqlx::query_scalar("SELECT used_count FROM vouchers WHERE code='CONCURRENT3K'")
                .fetch_one(&fixture.pool).await?;
            anyhow::ensure!(uses == 1, "retry without a voucher changed the recorded quota usage");
            let sold: i64 = sqlx::query_scalar("SELECT sold_count FROM content_flash_products WHERE flash_sale_id=$1")
                .bind(voucher_flash_id).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(sold == 2, "retry and replay did not leave exactly two flash units sold: {sold}");
            Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_replays_identical_concurrent_confirmations() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, _, address, client| {
            let url = format!("http://{address}/checkout");
            let replay_sale_id = Uuid::new_v4();
            sqlx::query("INSERT INTO content_flash_sales(id,name,start_date,end_date,is_active) VALUES($1,'Fixture Replay Flash',now()-interval '1 hour',now()+interval '1 hour',true)")
                .bind(replay_sale_id).execute(&fixture.pool).await?;
            sqlx::query("INSERT INTO content_flash_products(flash_sale_id,product_id,discount_type,discount_value,stock) SELECT $1,id,'fixed',1000,1 FROM products WHERE code='CHECKOUT-TEST'")
                .bind(replay_sale_id).execute(&fixture.pool).await?;
            sqlx::query("INSERT INTO vouchers(code,kind,discount_type,discount_value,max_uses,min_purchase) VALUES('REPLAY1K','discount','fixed',1000,1,0)")
                .execute(&fixture.pool).await?;
            let replay_key = Uuid::new_v4().to_string();
            let (orders, jobs, events, keys) = checkout_record_totals(&fixture.pool).await?;
            let confirm = || checkout_preview_form(
                &client, &url, &replay_key, "fixture-parallel-replay", "081234567890", "REPLAY1K", "confirm",
            ).send();
            let (first, second) = tokio::join!(confirm(), confirm());
            let (first, second) = (first?, second?);
            anyhow::ensure!(first.status() == StatusCode::CREATED && second.status() == StatusCode::CREATED,
                "identical concurrent confirmations returned {} and {}", first.status(), second.status());
            let first = first.text().await?;
            anyhow::ensure!(first == second.text().await?
                && first.contains("<dt>Voucher diskon</dt><dd>REPLAY1K</dd>")
                && first.contains("<dt>Total</dt><dd><strong>Rp11.500</strong></dd>"),
                "identical concurrent confirmations did not return the same discounted receipt");
            let (invoice, provider_amount): (String, i64) = sqlx::query_as(
                "SELECT gt.invoice_number, (po.payload->>'amount')::bigint
                 FROM guest_transactions gt JOIN provider_outbox po ON po.ref_id = gt.invoice_number
                 WHERE gt.target='fixture-parallel-replay'",
            ).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(first.contains(&format!("<dt>Invoice uji</dt><dd>{}</dd>", html_escape(&invoice)))
                && provider_amount == 10_000,
                "concurrent replay must return the saved invoice and queue Rp10.000 after discounts, without the payment fee");
            let claims: (i64, i64) = sqlx::query_as(
                "SELECT (SELECT sold_count FROM content_flash_products WHERE flash_sale_id=$1),
                        (SELECT used_count FROM vouchers WHERE code='REPLAY1K')",
            ).bind(replay_sale_id).fetch_one(&fixture.pool).await?;
            anyhow::ensure!(claims == (1, 1),
                "identical concurrent confirmations must consume one flash unit and one voucher use: {claims:?}");
            let totals = checkout_record_totals(&fixture.pool).await?;
            anyhow::ensure!(totals == (orders + 1, jobs + 1, events + 1, keys + 1),
                "identical concurrent confirmations must create one order, outbox job, status event, and idempotency record: {totals:?}");
            Ok(())
    }).await
}

async fn checkout_record_totals(pool: &sqlx::PgPool) -> sqlx::Result<(i64, i64, i64, i64)> {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM guest_transactions), (SELECT count(*) FROM provider_outbox),
                (SELECT count(*) FROM guest_transaction_status_events), (SELECT count(*) FROM guest_checkout_idempotency)",
    ).fetch_one(pool).await
}

#[tokio::test]
#[ignore = "requires disposable loopback PostgreSQL and Redis"]
async fn checkout_preview_http_rejects_conflicting_voucher_confirmation() -> anyhow::Result<()> {
    with_checkout_preview(async |fixture, _, address, client| {
            let url = format!("http://{address}/checkout");
            let lookup_url = format!("http://{address}/check-transaction");
            let phone = "081234567890";
            let confirm = |key: &str, target: &str, code: &str|
                checkout_preview_form(&client, &url, key, target, phone, code, "confirm").send();
            let checkout_counts = || checkout_record_totals(&fixture.pool);
            sqlx::query("INSERT INTO vouchers(code,kind,discount_type,discount_value,max_uses,min_purchase) VALUES('CONFLICT1K','discount','fixed',1000,1,0)")
                .execute(&fixture.pool).await?;
            let conflict_key = Uuid::new_v4().to_string();
            let target = "fixture-parallel-voucher-conflict";
            let (orders, jobs, events, keys) = checkout_counts().await?;
            let (discounted, regular) = tokio::join!(
                confirm(&conflict_key, target, "CONFLICT1K"),
                confirm(&conflict_key, target, ""),
            );
            let (discounted, regular) = (discounted?, regular?);
            let (expected_total, expected_code, expected_uses, winner, rejected) = match (discounted.status(), regular.status()) {
                (StatusCode::CREATED, StatusCode::CONFLICT) => (12_500, Some("CONFLICT1K"), 1, discounted, regular),
                (StatusCode::CONFLICT, StatusCode::CREATED) => (13_500, None, 0, regular, discounted),
                statuses => anyhow::bail!("conflicting confirmations did not produce one order and one conflict: {statuses:?}"),
            };
            let expected_conflict_counts = (orders + 1, jobs + 1, events + 1, keys + 1);
            anyhow::ensure!(checkout_counts().await? == expected_conflict_counts,
                "conflicting confirmations did not create exactly one order, provider job, status event, and idempotency record");
            let winning_order = || sqlx::query_as::<_, (Uuid, String, i64, Option<String>, i64, String, String,
                chrono::DateTime<chrono::Utc>, i64, i64, Option<i64>, Option<i64>)>(
                "SELECT gt.id, gt.invoice_number, gt.total_amount, gt.discount_voucher_code, (po.payload->>'amount')::bigint,
                        gt.payment_status, gt.transaction_status, gt.expired_at, gt.amount, gt.admin_fee,
                        gt.discount_amount, gt.base_amount
                 FROM guest_transactions gt JOIN provider_outbox po ON po.ref_id = gt.invoice_number WHERE gt.target=$1",
            ).bind(target).fetch_one(&fixture.pool);
            let winning_order_before_replay = winning_order().await?;
            let (winning_order_id, ref invoice, total, ref voucher, provider_amount, ref payment_status,
                ref transaction_status, expired_at, amount, admin_fee, discount_amount, base_amount) =
                winning_order_before_replay;
            anyhow::ensure!(payment_status == "waiting_payment" && transaction_status == "pending",
                "winning checkout did not retain its initial payment and order statuses");
            let visible_invoice = html_escape(invoice);
            let winner = winner.text().await?;
            anyhow::ensure!(winner.contains(&format!("<dt>Invoice uji</dt><dd>{visible_invoice}</dd>"))
                && !rejected.text().await?.contains(&visible_invoice),
                "the confirmation responses did not keep the winning invoice exclusive to the matching payload");
            anyhow::ensure!(winner.contains("<dt>Harga produk</dt><dd>Rp12.000</dd>")
                && winner.contains("<dt>Biaya admin</dt><dd>Rp1.500</dd>")
                && winner.contains(&format!("<dt>Total</dt><dd><strong>Rp{}</strong></dd>", format_price(expected_total))),
                "the winning receipt did not show the product price, fee, and total");
            if let Some(code) = expected_code {
                anyhow::ensure!(winner.contains(&format!("<dt>Voucher diskon</dt><dd>{code}</dd>"))
                    && winner.contains("<dt>Potongan</dt><dd>Rp1.000</dd>"),
                    "the winning receipt omitted its voucher or discount");
            } else {
                anyhow::ensure!(!winner.contains("<dt>Voucher diskon</dt>") && !winner.contains("<dt>Potongan</dt>"),
                    "the voucher-free winning receipt displayed voucher details");
            }
            let stored_conflict_key = digest_guest_idempotency_key(
                fixture.app_state().session_token_hash_secret.as_bytes(), &conflict_key,
            );
            let conflict_snapshot = || sqlx::query_as::<_, (String, i32, String, serde_json::Value)>(
                "SELECT i.state, i.response_status, gt.invoice_number, i.response_body
                 FROM guest_checkout_idempotency i JOIN guest_transactions gt ON gt.id=i.transaction_id
                 WHERE i.idempotency_key=$1",
            ).bind(&stored_conflict_key).fetch_one(&fixture.pool);
            let saved_winner = conflict_snapshot().await?;
            let saved_payment = &saved_winner.3["paymentInfo"];
            anyhow::ensure!(saved_winner.0 == "completed" && saved_winner.1 == 201 && &saved_winner.2 == invoice
                && saved_winner.3["transaction"]["invoiceNumber"] == invoice.as_str()
                && saved_payment["amount"].as_i64() == Some(expected_total - CHECKOUT_FIXTURE_ADMIN_FEE)
                && saved_payment["adminFee"].as_i64() == Some(CHECKOUT_FIXTURE_ADMIN_FEE)
                && saved_payment.get("baseAmount") == expected_code.map(|_| serde_json::json!(12_000)).as_ref()
                && saved_payment.get("discountAmount") == expected_code.map(|_| serde_json::json!(1_000)).as_ref()
                && saved_payment["totalAmount"].as_i64() == Some(expected_total)
                && saved_payment.get("discountVoucherCode") == expected_code.map(serde_json::Value::from).as_ref(),
                "conflicting confirmations did not save the winning invoice and payment breakdown");
            let saved_deadline = saved_payment["expiredAt"].as_str()
                .ok_or_else(|| anyhow::anyhow!("winning checkout snapshot omitted its payment deadline"))?;
            let snapshot_expiry = chrono::DateTime::parse_from_rfc3339(saved_deadline)?;
            anyhow::ensure!(snapshot_expiry.timestamp_micros() == expired_at.timestamp_micros(),
                "winning checkout snapshot deadline did not match the saved order");
            anyhow::ensure!(winner.contains(&format!("<dt>Batas pembayaran</dt><dd><time datetime='{saved_deadline}'>")),
                "winning checkout receipt did not show its saved payment deadline");
            let winning_events = || sqlx::query_as::<_, (String, serde_json::Value)>(
                "SELECT status, payload FROM guest_transaction_status_events WHERE transaction_id=$1",
            ).bind(winning_order_id).fetch_all(&fixture.pool);
            let events_after_conflict = winning_events().await?;
            anyhow::ensure!(matches!(events_after_conflict.as_slice(), [(status, payload)]
                if status == "pending" && payload == &serde_json::json!({"source":"guest_checkout","invoiceNumber":invoice})),
                "conflicting confirmations did not save one pending event for the winning invoice: {events_after_conflict:?}");
            let winning_job = || sqlx::query_as::<_, (String, serde_json::Value)>(
                "SELECT state,payload FROM provider_outbox WHERE ref_id=$1",
            ).bind(invoice).fetch_one(&fixture.pool);
            let job_after_conflict = winning_job().await?;
            anyhow::ensure!(job_after_conflict.0 == "pending"
                && job_after_conflict.1["guestTransactionId"] == winning_order_id.to_string()
                && job_after_conflict.1["invoiceNumber"] == invoice.as_str(),
                "conflicting confirmations did not queue the winning order's provider job");
            let ensure_conflict_state_unchanged = async |attempt: &'static str| {
                anyhow::ensure!(checkout_counts().await? == expected_conflict_counts,
                    "{attempt} changed order, outbox, status event, or idempotency counts");
                anyhow::ensure!(conflict_snapshot().await? == saved_winner,
                    "{attempt} changed the saved winning response");
                anyhow::ensure!(winning_events().await? == events_after_conflict,
                    "{attempt} changed the winning order's status event");
                anyhow::ensure!(winning_job().await? == job_after_conflict,
                    "{attempt} changed the winning order's provider job");
                anyhow::ensure!(winning_order().await? == winning_order_before_replay,
                    "{attempt} changed the saved winning order");
                let used: i64 = sqlx::query_scalar("SELECT used_count FROM vouchers WHERE code='CONFLICT1K'")
                    .fetch_one(&fixture.pool).await?;
                anyhow::ensure!(used == expected_uses, "{attempt} changed voucher usage: {used}");
                Ok::<_, anyhow::Error>(())
            };
            let losing_code = if expected_code.is_some() { "" } else { "CONFLICT1K" };
            let losing_replay = confirm(&conflict_key, target, losing_code).await?;
            anyhow::ensure!(losing_replay.status() == StatusCode::CONFLICT,
                "replaying the losing voucher selection returned {}", losing_replay.status());
            let losing_replay = losing_replay.text().await?;
            anyhow::ensure!(!losing_replay.contains(invoice.as_str()) && !losing_replay.contains(&visible_invoice)
                && !losing_replay.contains("<dt>Invoice uji</dt>") && !losing_replay.contains("<dt>Total</dt>"),
                "replaying the losing voucher selection disclosed the winning invoice or receipt");
            ensure_conflict_state_unchanged("losing retry").await?;
            let replay = confirm(&conflict_key, target, expected_code.unwrap_or("")).await?;
            anyhow::ensure!(replay.status() == StatusCode::CREATED && replay.text().await? == winner,
                "replaying the winning submission after a conflict did not return its original receipt");
            ensure_conflict_state_unchanged("winning replay").await?;
            anyhow::ensure!(total == expected_total && voucher.as_deref() == expected_code
                && admin_fee == CHECKOUT_FIXTURE_ADMIN_FEE
                && amount == expected_total - CHECKOUT_FIXTURE_ADMIN_FEE && provider_amount == amount
                && discount_amount == expected_code.map(|_| 1_000) && base_amount == expected_code.map(|_| 12_000),
                "conflicting confirmations did not persist the winning price breakdown and provider amount");
            let winner_lookup = client.post(&lookup_url)
                .header("host", "127.0.0.1:19012")
                .header("origin", "http://127.0.0.1:19012")
                .header("referer", "http://127.0.0.1:19012/check-transaction")
                .form(&[("invoiceNumber", invoice.as_str()), ("whatsapp", phone)])
                .send().await?;
            anyhow::ensure!(winner_lookup.status() == StatusCode::OK,
                "winning invoice lookup after conflict returned {}", winner_lookup.status());
            let winner_lookup = winner_lookup.text().await?;
            anyhow::ensure!(winner_lookup.contains(&format!("<dt>Invoice uji</dt><dd>{visible_invoice}</dd>"))
                && winner_lookup.contains(&format!("<dt>Total</dt><dd><strong>Rp{}</strong></dd>", format_price(expected_total)))
                && winner_lookup.contains("<dt>Status pembayaran</dt><dd>Menunggu pembayaran</dd>")
                && winner_lookup.contains("<dt>Status pesanan</dt><dd>Menunggu proses</dd>")
                && winner_lookup.contains(&format!("<dt>Batas pembayaran</dt><dd><time datetime='{}'>", expired_at.to_rfc3339())),
                "winning invoice lookup did not show the saved total, statuses, and payment deadline");
            ensure_conflict_state_unchanged("winning invoice lookup").await?;
            Ok(())
    }).await
}
