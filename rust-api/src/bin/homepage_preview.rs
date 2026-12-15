use hmac::{Hmac, Mac};
use rand::RngCore;
use std::{collections::HashMap, env, net::SocketAddr};
use webtopup_rust_api::services::product_description::sanitize_product_description;

use axum::{
    extract::{DefaultBodyLimit, Form, Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
    Router,
};
use sqlx::{PgPool, Row};
use webtopup_rust_api::homepage_preview::{
    normalize_lookup_identity, render_article_detail, render_articles, render_flash_sales,
    render_homepage, render_operator_detail, render_operators, render_payment_categories,
    render_product_type_detail, render_product_types, render_products, render_reward_detail,
    render_rewards, render_transaction_lookup, ArticleDetailPage, ArticlesPage, CatalogProduct,
    CatalogProductType, Category, FlashSalesPage, HomePage, LookupInputError, Operator,
    OperatorDetailPage, OperatorsPage, PaymentCategoriesPage, PreviewArticle, PreviewFlashProduct,
    PreviewFlashSale, PreviewPaymentCategory, PreviewReward, ProductTypeDetail, ProductTypesPage,
    ProductsPage, RewardDetailPage, RewardsPage, TransactionLookupPage, TransactionLookupResult,
};

const PAGE_SIZE: i64 = 20;

#[derive(Clone)]
struct PreviewState {
    pool: PgPool,
    redis_url: String,
    redis_namespace: String,
    lookup_hash_key: [u8; 32],
    port: u16,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let port = env::var("HOMEPAGE_PREVIEW_PORT")
        .unwrap_or_else(|_| "19010".into())
        .parse::<u16>()?;
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(address).await?;
    #[cfg(unix)]
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    #[cfg(unix)]
    let mut interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
    let (admin_url, redis_url) = fixture_urls_from_env(|key| env::var(key).ok())?;
    let fixture =
        webtopup_rust_api::identity_fixture::CatalogFixture::create(&admin_url, &redis_url)
            .await
            .map_err(|e| {
                eprintln!("catalog fixture initialization failed: {e:#}");
                e
            })?;
    let pool = fixture.pool.clone();
    if let Err(error) = seed_catalog_fixture(&pool).await {
        let cleanup = fixture.cleanup().await;
        return match cleanup {
            Ok(()) => Err(error),
            Err(cleanup_error) => {
                Err(error.context(format!("catalog fixture cleanup failed: {cleanup_error:#}")))
            }
        };
    }
    let mut lookup_hash_key = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut lookup_hash_key);
    let app = Router::new()
        .route("/", get(homepage))
        .route("/products", get(products))
        .route("/product-types", get(product_types))
        .route("/operators", get(operators))
        .route("/articles", get(articles))
        .route("/articles/{slug}", get(article_detail))
        .route("/flash-sales", get(flash_sales))
        .route("/payment-categories", get(payment_categories))
        .route("/rewards", get(rewards))
        .route("/rewards/{id}", get(reward_detail))
        .route("/operators/{slug}", get(operator_detail))
        .route("/products/types/{identifier}", get(product_type_detail))
        .route("/favicon.ico", get(|| async { StatusCode::NO_CONTENT }))
        .route(
            "/check-transaction",
            get(transaction_lookup)
                .post(check_transaction)
                .layer(DefaultBodyLimit::max(4096)),
        )
        .with_state(PreviewState {
            pool,
            redis_url: fixture.redis_url.clone(),
            redis_namespace: fixture.redis_namespace.clone(),
            lookup_hash_key,
            port,
        });

    let shutdown = async move {
        #[cfg(unix)]
        tokio::select! {_ = term.recv()=>{},_ = interrupt.recv()=>{}}
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
        }
    };
    eprintln!("Rust homepage preview listening on http://{address}");
    let result = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await;
    let cleanup = fixture.cleanup().await;
    result?;
    cleanup?;
    Ok(())
}

async fn seed_catalog_fixture(pool: &PgPool) -> anyhow::Result<()> {
    let category = uuid::Uuid::new_v4();
    let operator = uuid::Uuid::new_v4();
    let kind = uuid::Uuid::new_v4();
    let hidden = uuid::Uuid::new_v4();
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO categories(id,slug,name,category_id,icon,sort_order,status,is_active) VALUES($1,$2,'Fixture Game',900101,'🎮',0,true,true)").bind(category).bind(format!("fixture-game-{}",category.simple())).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO operators(id,category_id,slug,name,operator_id,icon,status) VALUES($1,$2,$3,'Fixture Operator',900102,'🎮',true)").bind(operator).bind(category).bind(format!("fixture-operator-{}",operator.simple())).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO product_types(id,type_id,category_id,operator_id,name,slug,icon,open_time,close_time,open_24_hours,estimated_delivery,process_type,description,status) VALUES($1,900103,$2,$3,'Fixture Voucher',$4,'🎟','09:00','17:00',false,'Five minutes','auto','<p>Detail <strong>fixture</strong></p><script>alert(1)</script>',true)").bind(kind).bind(category).bind(operator).bind(format!("fixture-voucher-{}",kind.simple())).execute(&mut *tx).await?;
    let product_code = format!("FIXTURE-DETAIL-{}", kind.simple());
    sqlx::query("INSERT INTO products(code,name,operator_id,category_id,product_type_id,category,brand,payment_type,icon,reward_points,cost_price,price_basic,price_gold,price_platinum,vendor_name,vendor_sku,status,sort_order) VALUES($1,'Fixture Product',$2,$3,$4,'Fixture Game','Fixture Operator','prabayar','🎟',99101,999999,2000,1700,1200,'FIXTURE-SECRET-VENDOR','FIXTURE-SECRET-SKU',true,0)").bind(&product_code).bind(operator).bind(category).bind(kind).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO product_types(id,type_id,category_id,operator_id,name,slug,status) VALUES($1,900104,$2,$3,'Hidden Fixture Type',$4,false)").bind(hidden).bind(category).bind(operator).bind(format!("hidden-type-{}",hidden.simple())).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO content_sliders(id,name,image,link,status,lifecycle,sort_order) VALUES($1,'Visible Fixture Slider','https://image.invalid/banner.webp','/promo?source=fixture&slot=1',true,'active',0),($2,'Hidden Fixture Slider','https://image.invalid/hidden.webp','/hidden',false,'active',1)").bind(uuid::Uuid::new_v4()).bind(uuid::Uuid::new_v4()).execute(&mut *tx).await?;
    let active_sale = uuid::Uuid::new_v4();
    let sold_out_sale = uuid::Uuid::new_v4();
    let future_sale = uuid::Uuid::new_v4();
    sqlx::query("INSERT INTO content_flash_sales(id,name,start_date,end_date,is_active) VALUES($1,'Active Fixture Promo',now()-interval '1 day',now()+interval '1 day',true),($2,'Sold Out Fixture Promo',now()-interval '1 day',now()+interval '1 day',true),($3,'Future Fixture Promo',now()+interval '1 day',now()+interval '2 days',true)").bind(active_sale).bind(sold_out_sale).bind(future_sale).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO content_flash_products(flash_sale_id,product_id,discount_type,discount_value,stock,sold_count) VALUES($1,(SELECT id FROM products WHERE code=$4),'percentage',25,5,0),($2,(SELECT id FROM products WHERE code=$4),'fixed',500,1,1),($3,(SELECT id FROM products WHERE code=$4),'fixed',100,5,0)").bind(active_sale).bind(sold_out_sale).bind(future_sale).bind(&product_code).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO content_articles(id,title,slug,excerpt,content,category,status,image) VALUES($1,'Visible Fixture Article','visible-fixture','Published excerpt <safe>','<p>Not rendered</p>','News','published','https://image.invalid/article.webp'),($2,'Draft Fixture Article','draft-fixture','Draft excerpt','<script>unsafe</script>','Drafts','draft','https://image.invalid/draft.webp')").bind(uuid::Uuid::new_v4()).bind(uuid::Uuid::new_v4()).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO payment_categories(id,name,slug,icon,sort_order,status) VALUES($1,'Fixture Bank','fixture-bank','🏦',1,'active'),($2,'Hidden Fixture Bank','hidden-fixture-bank','🏦',2,'inactive')").bind(uuid::Uuid::new_v4()).bind(uuid::Uuid::new_v4()).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO rewards(name,description,points_required,stock,image_url,category,status) VALUES('Fixture Gift','Public reward <safe>',250,8,'https://image.invalid/reward.webp','Merch',true),('Hidden Fixture Gift','Hidden description',50,1,'https://image.invalid/hidden-reward.webp','Hidden',false)").execute(&mut *tx).await?;
    sqlx::query("INSERT INTO site_settings(key,value) VALUES('footerText',to_jsonb('Fixture footer <safe>'::text)),('termsUrl',to_jsonb('/terms-fixture'::text)),('privacyUrl',to_jsonb('https://privacy.example/fixture'::text)) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

fn fixture_urls_from_env(
    mut get: impl FnMut(&str) -> Option<String>,
) -> anyhow::Result<(String, String)> {
    require_fixture_urls(
        get("HOMEPAGE_FIXTURE_ADMIN_URL"),
        get("HOMEPAGE_FIXTURE_REDIS_URL"),
    )
}

fn require_fixture_urls(
    admin_url: Option<String>,
    redis_url: Option<String>,
) -> anyhow::Result<(String, String)> {
    let admin_url = admin_url
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| {
            anyhow::anyhow!("HOMEPAGE_FIXTURE_ADMIN_URL is required; DATABASE_URL is never used")
        })?;
    let redis_url = redis_url
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| anyhow::anyhow!("HOMEPAGE_FIXTURE_REDIS_URL is required"))?;
    Ok((admin_url, redis_url))
}

async fn homepage(
    State(state): State<PreviewState>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    match load_homepage(&state.pool, &query).await {
        Ok(page) => html_response(render_homepage(&page)),
        Err(error) => {
            eprintln!("homepage preview query failed: {error}");
            unavailable()
        }
    }
}

async fn articles(State(state): State<PreviewState>) -> Response {
    match load_articles(&state.pool).await {
        Ok(page) => html_response(render_articles(&page)),
        Err(error) => {
            eprintln!("article preview query failed: {error}");
            unavailable()
        }
    }
}

async fn load_articles(pool: &PgPool) -> Result<ArticlesPage, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *tx)
        .await?;
    let rows=sqlx::query("SELECT title,excerpt,category,slug FROM content_articles WHERE status='published' ORDER BY created_at DESC,id DESC LIMIT 50").fetch_all(&mut *tx).await?;
    let articles = rows
        .iter()
        .map(|row| PreviewArticle {
            title: row.get("title"),
            excerpt: row.get("excerpt"),
            category: row.get("category"),
            slug: row.get("slug"),
        })
        .collect();
    let (brand, _, _) = load_branding(&mut tx).await?;
    tx.commit().await?;
    Ok(ArticlesPage { brand, articles })
}
async fn article_detail(State(state): State<PreviewState>, Path(slug): Path<String>) -> Response {
    if slug.is_empty()
        || slug.len() > 120
        || slug
            .bytes()
            .any(|b| !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
    {
        return article_not_found();
    }
    match load_article_detail(&state.pool, &slug).await {
        Ok(Some(page)) => html_response(render_article_detail(&page)),
        Ok(None) => article_not_found(),
        Err(error) => {
            eprintln!("article detail preview query failed: {error}");
            unavailable()
        }
    }
}

async fn load_article_detail(
    pool: &PgPool,
    slug: &str,
) -> Result<Option<ArticleDetailPage>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *tx)
        .await?;
    let row=sqlx::query("SELECT title,excerpt,category,content FROM content_articles WHERE slug=$1 AND status='published'").bind(slug).fetch_optional(&mut *tx).await?;
    let Some(row) = row else {
        tx.commit().await?;
        return Ok(None);
    };
    let (brand, _, _) = load_branding(&mut tx).await?;
    let page = ArticleDetailPage {
        brand,
        title: row.get("title"),
        excerpt: row.get("excerpt"),
        category: row.get("category"),
        sanitized_content: sanitize_product_description(&row.get::<String, _>("content")),
    };
    tx.commit().await?;
    Ok(Some(page))
}

fn article_not_found() -> Response {
    html_response_with_status(StatusCode::NOT_FOUND,"<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Artikel tidak ditemukan</title></head><body><main><h1>Artikel tidak ditemukan</h1><p>Artikel ini tidak tersedia.</p><a href=\"/articles\">Kembali ke artikel</a></main></body></html>".into())
}

async fn operators(
    State(state): State<PreviewState>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    match load_operators(&state.pool, &query).await {
        Ok(page) => html_response(render_operators(&page)),
        Err(error) => {
            eprintln!("operator directory preview query failed: {error}");
            unavailable()
        }
    }
}

async fn load_operators(
    pool: &PgPool,
    query: &HashMap<String, String>,
) -> Result<OperatorsPage, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *tx)
        .await?;
    let category_rows=sqlx::query("SELECT name,slug,icon FROM catalog_categories WHERE status OR is_active ORDER BY sort_order,name,id LIMIT 200").fetch_all(&mut *tx).await?;
    let categories = category_rows
        .iter()
        .map(|row| Category {
            name: row.get("name"),
            slug: row.get("slug"),
            icon: row
                .try_get::<Option<String>, _>("icon")
                .ok()
                .flatten()
                .unwrap_or_default(),
        })
        .collect::<Vec<_>>();
    let requested_category = query.get("category").cloned();
    let selected_category = requested_category
        .as_ref()
        .filter(|slug| categories.iter().any(|category| &category.slug == *slug))
        .cloned();
    let category_filter_invalid = requested_category.is_some() && selected_category.is_none();
    let category_filter = requested_category.as_deref().map(|slug| {
        if category_filter_invalid {
            "__invalid_category_filter__"
        } else {
            slug
        }
    });
    let rows=sqlx::query("SELECT o.name,o.slug,COALESCE(o.icon,'') AS icon,c.name AS category_name,c.slug AS category_slug FROM catalog_operators o JOIN catalog_categories c ON c.id=o.category_id WHERE o.status AND o.category_visible AND ($1::text IS NULL OR c.slug=$1) ORDER BY o.sort_order,o.name,o.id LIMIT 500").bind(category_filter).fetch_all(&mut *tx).await?;
    let operators = rows
        .iter()
        .map(|row| Operator {
            name: row.get("name"),
            slug: row.get("slug"),
            icon: row.get("icon"),
            category_name: row.get("category_name"),
            category_slug: row.get("category_slug"),
        })
        .collect();
    let (brand, _, _) = load_branding(&mut tx).await?;
    tx.commit().await?;
    Ok(OperatorsPage {
        brand,
        categories,
        operators,
        selected_category: selected_category.or(requested_category),
        category_filter_invalid,
    })
}

async fn operator_detail(
    State(state): State<PreviewState>,
    Path(slug): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let Some(category_slug) = query.get("category").map(String::as_str) else {
        return operator_not_found();
    };
    if category_slug.is_empty()
        || category_slug.len() > 120
        || category_slug
            .bytes()
            .any(|b| !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
    {
        return operator_not_found();
    }
    if slug.is_empty()
        || slug.len() > 120
        || slug
            .bytes()
            .any(|b| !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
    {
        return operator_not_found();
    }
    match load_operator_detail(&state.pool, &slug, category_slug).await {
        Ok(Some(mut page)) => {
            if query.get("category").map(String::as_str) != page.return_category.as_deref() {
                page.return_category = None;
            }
            html_response(render_operator_detail(&page))
        }
        Ok(None) => operator_not_found(),
        Err(error) => {
            eprintln!("operator detail preview query failed: {error}");
            unavailable()
        }
    }
}

async fn load_operator_detail(
    pool: &PgPool,
    slug: &str,
    category_slug: &str,
) -> Result<Option<OperatorDetailPage>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *tx)
        .await?;
    let row=sqlx::query("SELECT o.name,o.icon,c.name AS category_name,c.slug AS category_slug FROM catalog_operators o JOIN catalog_categories c ON c.id=o.category_id WHERE o.slug=$1 AND c.slug=$2 AND o.status AND o.category_visible LIMIT 1").bind(slug).bind(category_slug).fetch_optional(&mut *tx).await?;
    let Some(row) = row else {
        tx.commit().await?;
        return Ok(None);
    };
    let (brand, _, _) = load_branding(&mut tx).await?;
    let page = OperatorDetailPage {
        brand,
        name: row.get("name"),
        category_name: row.get("category_name"),
        icon: row
            .try_get::<Option<String>, _>("icon")?
            .unwrap_or_default(),
        return_category: Some(row.get("category_slug")),
    };
    tx.commit().await?;
    Ok(Some(page))
}

fn operator_not_found() -> Response {
    html_response_with_status(StatusCode::NOT_FOUND,"<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Operator tidak ditemukan</title></head><body><main><h1>Operator tidak ditemukan</h1><p>Operator ini tidak tersedia.</p><a href=\"/\">Kembali ke katalog</a></main></body></html>".into())
}

async fn flash_sales(State(state): State<PreviewState>) -> Response {
    match load_flash_sales(&state.pool).await {
        Ok(page) => html_response(render_flash_sales(&page)),
        Err(error) => {
            eprintln!("flash sale preview query failed: {error}");
            unavailable()
        }
    }
}

async fn load_flash_sales(pool: &PgPool) -> Result<FlashSalesPage, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *tx)
        .await?;
    let rows=sqlx::query("SELECT s.id AS sale_id,s.name AS sale_name,p.name AS product_name,p.price_basic,fp.discount_type,fp.discount_value FROM content_flash_sales s JOIN content_flash_products fp ON fp.flash_sale_id=s.id AND fp.sold_count<fp.stock JOIN products p ON p.id=fp.product_id AND p.status JOIN categories c ON c.id=p.category_id AND c.status JOIN operators o ON o.id=p.operator_id AND o.status JOIN product_types t ON t.id=p.product_type_id AND t.status WHERE s.is_active AND s.start_date<=now() AND s.end_date>=now() ORDER BY s.start_date,s.id,p.id LIMIT 100").fetch_all(&mut *tx).await?;
    let mut sales: Vec<PreviewFlashSale> = Vec::new();
    let mut current = None;
    for row in &rows {
        let id: uuid::Uuid = row.get("sale_id");
        if current != Some(id) {
            sales.push(PreviewFlashSale {
                name: row.get("sale_name"),
                products: Vec::new(),
            });
            current = Some(id);
        }
        let base_price: i64 = row.get("price_basic");
        let discount_type: String = row.get("discount_type");
        let discount_value: i64 = row.get("discount_value");
        let offer_price = webtopup_rust_api::services::flash_sales::flash_price(
            base_price,
            &discount_type,
            discount_value,
        );
        sales
            .last_mut()
            .expect("sale was inserted")
            .products
            .push(PreviewFlashProduct {
                name: row.get("product_name"),
                base_price,
                offer_price,
            });
    }
    let (brand, _, _) = load_branding(&mut tx).await?;
    tx.commit().await?;
    Ok(FlashSalesPage { brand, sales })
}

async fn rewards(State(state): State<PreviewState>) -> Response {
    match load_rewards(&state.pool).await {
        Ok(page) => html_response(render_rewards(&page)),
        Err(error) => {
            eprintln!("reward preview query failed: {error}");
            unavailable()
        }
    }
}

async fn load_rewards(pool: &PgPool) -> Result<RewardsPage, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *tx)
        .await?;
    let rows=sqlx::query("SELECT id,name,description,category,points_required FROM rewards WHERE status ORDER BY points_required,id LIMIT 100").fetch_all(&mut *tx).await?;
    let rewards = rows
        .iter()
        .map(|row| PreviewReward {
            id: row.get("id"),
            name: row.get("name"),
            description: row.get("description"),
            category: row.get("category"),
            points_required: row.get("points_required"),
        })
        .collect();
    let (brand, _, _) = load_branding(&mut tx).await?;
    tx.commit().await?;
    Ok(RewardsPage { brand, rewards })
}
async fn reward_detail(State(state): State<PreviewState>, Path(raw_id): Path<String>) -> Response {
    let Ok(id) = raw_id.parse::<i64>() else {
        return reward_not_found();
    };
    if id <= 0 || raw_id != id.to_string() {
        return reward_not_found();
    }
    match load_reward_detail(&state.pool, id).await {
        Ok(Some(page)) => html_response(render_reward_detail(&page)),
        Ok(None) => reward_not_found(),
        Err(error) => {
            eprintln!("reward detail preview query failed: {error}");
            unavailable()
        }
    }
}

async fn load_reward_detail(
    pool: &PgPool,
    id: i64,
) -> Result<Option<RewardDetailPage>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *tx)
        .await?;
    let row = sqlx::query(
        "SELECT name,description,category,points_required FROM rewards WHERE id=$1 AND status",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        tx.commit().await?;
        return Ok(None);
    };
    let (brand, _, _) = load_branding(&mut tx).await?;
    let page = RewardDetailPage {
        brand,
        name: row.get("name"),
        description: row.get("description"),
        category: row.get("category"),
        points_required: row.get("points_required"),
    };
    tx.commit().await?;
    Ok(Some(page))
}

fn reward_not_found() -> Response {
    html_response_with_status(StatusCode::NOT_FOUND,"<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Hadiah tidak ditemukan</title></head><body><main><h1>Hadiah tidak ditemukan</h1><p>Hadiah ini tidak tersedia.</p><a href=\"/rewards\">Kembali ke hadiah</a></main></body></html>".into())
}

async fn payment_categories(State(state): State<PreviewState>) -> Response {
    match load_payment_categories(&state.pool).await {
        Ok(page) => html_response(render_payment_categories(&page)),
        Err(error) => {
            eprintln!("payment category preview query failed: {error}");
            unavailable()
        }
    }
}

async fn load_payment_categories(pool: &PgPool) -> Result<PaymentCategoriesPage, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *tx)
        .await?;
    let rows=sqlx::query("SELECT name,icon FROM payment_categories WHERE status='active' ORDER BY sort_order ASC,created_at DESC LIMIT 100").fetch_all(&mut *tx).await?;
    let categories = rows
        .iter()
        .map(|row| PreviewPaymentCategory {
            name: row.get("name"),
            icon: row.get("icon"),
        })
        .collect();
    let (brand, _, _) = load_branding(&mut tx).await?;
    tx.commit().await?;
    Ok(PaymentCategoriesPage { brand, categories })
}

async fn products(
    State(state): State<PreviewState>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    match load_products(&state.pool, &query).await {
        Ok(page) => html_response(render_products(&page)),
        Err(error) => {
            eprintln!("product preview query failed: {error}");
            unavailable()
        }
    }
}

async fn product_types(
    State(state): State<PreviewState>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    match load_product_types(&state.pool, &query).await {
        Ok(page) => html_response(render_product_types(&page)),
        Err(error) => {
            eprintln!("product type preview query failed: {error}");
            unavailable()
        }
    }
}

async fn load_product_types(
    pool: &PgPool,
    query: &HashMap<String, String>,
) -> Result<ProductTypesPage, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *tx)
        .await?;
    let category_rows=sqlx::query("SELECT id,name,slug,icon FROM catalog_categories WHERE status OR is_active ORDER BY sort_order,name,id LIMIT 200").fetch_all(&mut *tx).await?;
    let categories = category_rows
        .iter()
        .map(|row| Category {
            name: row.get("name"),
            slug: row.get("slug"),
            icon: row
                .try_get::<Option<String>, _>("icon")
                .ok()
                .flatten()
                .unwrap_or_default(),
        })
        .collect::<Vec<_>>();
    let selected_category = query
        .get("category")
        .filter(|slug| categories.iter().any(|v| &v.slug == *slug))
        .cloned();
    let operator_rows=sqlx::query("SELECT o.id,o.name,o.slug,o.icon,o.category_name,c.slug AS category_slug FROM catalog_operators o JOIN catalog_categories c ON c.id=o.category_id WHERE o.status AND o.category_visible AND ($1::text IS NULL OR c.slug=$1) ORDER BY o.sort_order,o.name,o.id LIMIT 500").bind(selected_category.as_deref()).fetch_all(&mut *tx).await?;
    let operators = operator_rows
        .iter()
        .map(|row| Operator {
            name: row.get("name"),
            slug: row.get("slug"),
            icon: row
                .try_get::<Option<String>, _>("icon")
                .ok()
                .flatten()
                .unwrap_or_default(),
            category_name: row.get("category_name"),
            category_slug: row.get("category_slug"),
        })
        .collect::<Vec<_>>();
    let selected_operator = query
        .get("operator")
        .filter(|slug| operators.iter().any(|v| &v.slug == *slug))
        .cloned();
    let rows=sqlx::query("SELECT t.name,t.slug,COALESCE(t.icon,'') icon,c.name category_name,c.slug category_slug,o.name operator_name,o.slug operator_slug FROM catalog_product_types t JOIN catalog_categories cv ON cv.id=t.category_id JOIN categories c ON c.id=t.category_id JOIN catalog_operators o ON o.id=t.operator_id WHERE t.status AND t.parents_visible AND ($1::text IS NULL OR c.slug=$1) AND ($2::text IS NULL OR o.slug=$2) ORDER BY t.sort_order,t.name,t.id LIMIT 500").bind(selected_category.as_deref()).bind(selected_operator.as_deref()).fetch_all(&mut *tx).await?;
    let types = rows
        .iter()
        .map(|row| CatalogProductType {
            name: row.get("name"),
            slug: row.get("slug"),
            icon: row.get("icon"),
            category_name: row.get("category_name"),
            category_slug: row.get("category_slug"),
            operator_name: row.get("operator_name"),
            operator_slug: row.get("operator_slug"),
        })
        .collect();
    let (brand, _, _) = load_branding(&mut tx).await?;
    tx.commit().await?;
    Ok(ProductTypesPage {
        brand,
        categories,
        operators,
        types,
        selected_category,
        selected_operator,
    })
}

async fn transaction_lookup() -> Response {
    lookup_html_response(render_transaction_lookup(&TransactionLookupPage {
        invoice_input: String::new(),
        error: None,
        result: None,
    }))
}
async fn product_type_detail(
    State(state): State<PreviewState>,
    Path(identifier): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let identifier = identifier.trim();
    let category_slug = query.get("category").map(String::as_str);
    let operator_slug = query.get("operator").map(String::as_str);
    let slug_context_valid = category_slug.is_some_and(valid_preview_slug)
        && operator_slug.is_some_and(valid_preview_slug);
    if identifier.is_empty()
        || identifier.len() > 80
        || identifier
            .bytes()
            .any(|b| !(b.is_ascii_alphanumeric() || b"-_".contains(&b)))
    {
        return not_found_type();
    }
    let is_uuid = uuid::Uuid::parse_str(identifier).ok();
    if !valid_product_type_identifier(identifier, category_slug, operator_slug) {
        return not_found_type();
    }
    let mut tx = match state.pool.begin().await {
        Ok(tx) => tx,
        Err(_) => return unavailable(),
    };
    if sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *tx)
        .await
        .is_err()
    {
        return unavailable();
    }
    let row = if slug_context_valid {
        sqlx::query("SELECT t.id::text AS id,t.name,t.icon,t.open_time,t.close_time,t.open_24_hours,t.estimated_delivery,t.process_type,t.description,c.name AS category_name,o.name AS operator_name FROM catalog_product_types t JOIN catalog_categories c ON c.id=t.category_id JOIN catalog_operators o ON o.id=t.operator_id WHERE t.status AND t.parents_visible AND c.slug=$1 AND o.slug=$2 AND t.slug=$3 LIMIT 1")
            .bind(category_slug.unwrap())
            .bind(operator_slug.unwrap())
            .bind(identifier)
            .fetch_optional(&mut *tx)
            .await
    } else if let Some(id) = is_uuid {
        sqlx::query("SELECT t.id::text AS id,t.name,t.icon,t.open_time,t.close_time,t.open_24_hours,t.estimated_delivery,t.process_type,t.description,c.name AS category_name,o.name AS operator_name FROM catalog_product_types t JOIN catalog_categories c ON c.id=t.category_id JOIN catalog_operators o ON o.id=t.operator_id WHERE t.status AND t.parents_visible AND t.id=$1 LIMIT 1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
    } else {
        return not_found_type();
    };
    let row = match row {
        Ok(Some(row)) => row,
        Ok(None) => return not_found_type(),
        Err(_) => return unavailable(),
    };
    let brand = match load_branding(&mut tx).await {
        Ok((brand, _, _)) => brand,
        Err(_) => return unavailable(),
    };
    let detail = ProductTypeDetail {
        brand,
        name: row.get("name"),
        category_name: row.get("category_name"),
        operator_name: row.get("operator_name"),
        icon: row
            .try_get::<Option<String>, _>("icon")
            .ok()
            .flatten()
            .unwrap_or_default(),
        open_time: row.get("open_time"),
        close_time: row.get("close_time"),
        open_24_hours: row.get("open_24_hours"),
        estimated_delivery: row.get("estimated_delivery"),
        process_type: row.get("process_type"),
        sanitized_description: sanitize_product_description(&row.get::<String, _>("description")),
    };
    if tx.commit().await.is_err() {
        return unavailable();
    }
    html_response(render_product_type_detail(&detail))
}
fn valid_product_type_identifier(
    identifier: &str,
    category_slug: Option<&str>,
    operator_slug: Option<&str>,
) -> bool {
    uuid::Uuid::parse_str(identifier).is_ok()
        || (category_slug.is_some_and(valid_preview_slug)
            && operator_slug.is_some_and(valid_preview_slug))
}

fn valid_preview_slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 120
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

#[cfg(test)]
mod product_type_slug_context_tests {
    use super::*;

    #[test]
    fn slug_lookup_requires_both_parent_slugs_but_uuid_lookup_does_not() {
        let id = uuid::Uuid::new_v4().to_string();
        assert!(valid_product_type_identifier(&id, None, None));
        assert!(valid_product_type_identifier(
            "type-a",
            Some("game-a"),
            Some("operator-a")
        ));
        assert!(!valid_product_type_identifier(
            "type-a",
            None,
            Some("operator-a")
        ));
        assert!(!valid_product_type_identifier(
            "type-a",
            Some("game-a"),
            None
        ));
        assert!(!valid_product_type_identifier(
            "type-a",
            Some("Game A"),
            Some("operator-a")
        ));
        assert!(!valid_product_type_identifier(
            "type-a",
            Some("game-a"),
            Some("operator a")
        ));
    }
}
fn not_found_type() -> Response {
    let html = "<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Jenis produk tidak ditemukan</title></head><body><main><h1>Jenis produk tidak ditemukan</h1><p>Jenis produk tidak tersedia di katalog uji.</p><a href=\"/products\">Kembali ke katalog</a></main></body></html>";
    html_response_with_status(StatusCode::NOT_FOUND, html.into())
}

fn valid_preview_origin(headers: &HeaderMap, port: u16) -> bool {
    let expected_origin = format!("http://127.0.0.1:{port}");
    let expected_referer = format!("{expected_origin}/check-transaction");
    let expected_host = format!("127.0.0.1:{port}");
    let origin_valid = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|origin| origin == expected_origin || origin == "null");
    let referer_valid = headers
        .get(header::REFERER)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|referer| referer == expected_referer);
    let host_valid = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|host| host == expected_host);
    origin_valid && referer_valid && host_valid
}
async fn check_transaction(
    State(state): State<PreviewState>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    if !valid_preview_origin(&headers, state.port) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let invoice_input = form.get("invoiceNumber").cloned().unwrap_or_default();
    let whatsapp_input = form.get("whatsapp").cloned().unwrap_or_default();
    let (invoice, whatsapp) = match normalize_lookup_identity(&invoice_input, &whatsapp_input) {
        Ok(identity) => identity,
        Err(LookupInputError::Invoice) => {
            return lookup_html_response(render_transaction_lookup(&TransactionLookupPage {
                invoice_input,
                error: Some("Nomor invoice tidak valid".into()),
                result: None,
            }));
        }
        Err(LookupInputError::Whatsapp) => {
            return lookup_html_response(render_transaction_lookup(&TransactionLookupPage {
                invoice_input,
                error: Some("Nomor WhatsApp tidak valid".into()),
                result: None,
            }));
        }
    };

    let invoice_hash = match invoice_bucket_key(&state.lookup_hash_key, &invoice) {
        Ok(key) => key,
        Err(()) => return unavailable(),
    };
    match check_lookup_rate_limit(&state.redis_url, &state.redis_namespace, &invoice_hash).await {
        Ok(None) => {}
        Ok(Some(retry_seconds)) => {
            let mut response =
                lookup_html_response(render_transaction_lookup(&TransactionLookupPage {
                    invoice_input,
                    error: Some("Terlalu banyak percobaan. Coba lagi beberapa menit lagi.".into()),
                    result: None,
                }));
            response.headers_mut().insert(
                header::RETRY_AFTER,
                HeaderValue::from_str(&retry_seconds.to_string())
                    .unwrap_or(HeaderValue::from_static("600")),
            );
            return response;
        }
        Err(()) => return unavailable(),
    }

    match load_transaction_lookup(&state.pool, &invoice, &whatsapp).await {
        Ok(Some(result)) => {
            lookup_html_response(render_transaction_lookup(&TransactionLookupPage {
                invoice_input,
                error: None,
                result: Some(result),
            }))
        }
        Ok(None) => lookup_html_response(render_transaction_lookup(&TransactionLookupPage {
            invoice_input,
            error: Some("Transaksi tidak ditemukan. Periksa invoice dan nomor WhatsApp.".into()),
            result: None,
        })),
        Err(error) => {
            eprintln!("transaction lookup preview failed: {error}");
            unavailable()
        }
    }
}

async fn check_lookup_rate_limit(
    redis_url: &str,
    redis_namespace: &str,
    invoice_hash: &str,
) -> Result<Option<u64>, ()> {
    let client = redis::Client::open(redis_url).map_err(|_| ())?;
    let mut connection = client
        .get_multiplexed_async_connection()
        .await
        .map_err(|_| ())?;
    const SCRIPT: &str = r#"
local now = tonumber(ARGV[1])
local window_ms = tonumber(ARGV[2])
local limit = tonumber(ARGV[3])
local block_ms = tonumber(ARGV[4])
local max_retry = 0
for i = 1, #KEYS do
  local blocked = redis.call('GET', KEYS[i] .. ':blocked')
  if blocked then
    local retry_ms = tonumber(blocked) - now
    if retry_ms > 0 then
      max_retry = math.max(max_retry, math.ceil(retry_ms / 1000))
    else
      redis.call('DEL', KEYS[i] .. ':blocked')
    end
  end
  if not blocked or tonumber(blocked) <= now then
    local hits = redis.call('INCR', KEYS[i] .. ':hits')
    if hits == 1 then redis.call('PEXPIRE', KEYS[i] .. ':hits', window_ms) end
    if hits > limit then
      redis.call('SET', KEYS[i] .. ':blocked', tostring(now + block_ms), 'PX', block_ms)
      redis.call('PEXPIRE', KEYS[i] .. ':hits', block_ms)
      max_retry = math.max(max_retry, math.ceil(block_ms / 1000))
    end
  end
end
return max_retry
"#;
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| ())?
        .as_millis() as u64;
    let (ip_key, invoice_key) = lookup_rate_limit_keys(redis_namespace, invoice_hash);
    let script = redis::Script::new(SCRIPT);
    let mut invocation = script.prepare_invoke();
    invocation
        .key(ip_key)
        .key(invoice_key)
        .arg(now_ms)
        .arg(60_000_u64)
        .arg(10_u64)
        .arg(600_000_u64);
    let retry: u64 = invocation
        .invoke_async(&mut connection)
        .await
        .map_err(|_| ())?;
    Ok((retry > 0).then_some(retry))
}

fn lookup_rate_limit_keys(redis_namespace: &str, invoice_hash: &str) -> (String, String) {
    (
        format!("{redis_namespace}homepage-preview:guest-lookup:ip:127.0.0.1"),
        format!("{redis_namespace}homepage-preview:guest-lookup:invoice:{invoice_hash}"),
    )
}

fn invoice_bucket_key(secret: &[u8], invoice: &str) -> Result<String, ()> {
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret).map_err(|_| ())?;
    mac.update(b"rust-preview/guest-lookup/invoice/v1\0");
    mac.update(invoice.as_bytes());
    Ok(mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

async fn load_transaction_lookup(
    pool: &PgPool,
    invoice: &str,
    whatsapp: &str,
) -> Result<Option<TransactionLookupResult>, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *transaction)
        .await?;
    let row = sqlx::query("SELECT gt.invoice_number,gt.target,gt.server_id,gt.amount,gt.admin_fee,gt.unique_code,gt.total_amount,gt.payment_status,gt.transaction_status,gt.expired_at,gt.created_at,gt.sn,p.name AS product_name,pm.name AS payment_method_name,pm.account_number,pm.account_name FROM guest_transactions gt JOIN products p ON p.id=gt.product_id JOIN payment_methods pm ON pm.id=gt.payment_method_id WHERE gt.invoice_number=$1 AND gt.whatsapp=$2 LIMIT 1")
        .bind(invoice)
        .bind(whatsapp)
        .fetch_optional(&mut *transaction)
        .await?;
    let Some(row) = row else {
        transaction.rollback().await?;
        return Ok(None);
    };
    let result = TransactionLookupResult {
        invoice_number: row.get("invoice_number"),
        product_name: row.get("product_name"),
        target: row.get("target"),
        server_id: row.get("server_id"),
        amount: row.get("amount"),
        admin_fee: row.get("admin_fee"),
        unique_code: row.get("unique_code"),
        total_amount: row.get("total_amount"),
        payment_method_name: row.get("payment_method_name"),
        account_number: row.get("account_number"),
        account_name: row.get("account_name"),
        payment_status: row.get("payment_status"),
        transaction_status: row.get("transaction_status"),
        expired_at: row
            .get::<chrono::DateTime<chrono::Utc>, _>("expired_at")
            .to_rfc3339(),
        created_at: row
            .get::<chrono::DateTime<chrono::Utc>, _>("created_at")
            .to_rfc3339(),
        serial_number: row.get("sn"),
    };
    transaction.commit().await?;
    Ok(Some(result))
}

fn html_response(body: String) -> Response {
    html_response_with_status(StatusCode::OK, body)
}
fn html_response_with_status(status: StatusCode, body: String) -> Response {
    let mut response = (status, Html(body)).into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_SECURITY_POLICY,HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; img-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn lookup_html_response(body: String) -> Response {
    let mut response = html_response(body);
    response.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    response
}

fn unavailable() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        "Pratinjau katalog tidak tersedia.",
    )
        .into_response()
}

async fn load_preview_sliders(
    pool: &PgPool,
) -> Result<Vec<webtopup_rust_api::homepage_preview::PreviewSlider>, sqlx::Error> {
    for _ in 0..3 {
        let before: i64 =
            sqlx::query_scalar("SELECT revision FROM content_revisions WHERE domain='sliders'")
                .fetch_one(pool)
                .await?;
        let rows=sqlx::query("SELECT name,link FROM content_sliders WHERE lifecycle='active' AND status ORDER BY sort_order,id LIMIT 8").fetch_all(pool).await?;
        let after: i64 =
            sqlx::query_scalar("SELECT revision FROM content_revisions WHERE domain='sliders'")
                .fetch_one(pool)
                .await?;
        if before == after {
            return Ok(rows
                .iter()
                .map(|row| webtopup_rust_api::homepage_preview::PreviewSlider {
                    name: row.get("name"),
                    link: row.get("link"),
                })
                .collect());
        }
    }
    Err(sqlx::Error::Protocol(
        "public slider snapshot remained unstable".into(),
    ))
}

async fn load_homepage(
    pool: &PgPool,
    query: &HashMap<String, String>,
) -> Result<HomePage, sqlx::Error> {
    let sliders = load_preview_sliders(pool).await?;
    let mut transaction = pool.begin().await?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *transaction)
        .await?;
    let category_rows = sqlx::query(
        "SELECT name, slug, icon FROM catalog_categories WHERE status OR is_active ORDER BY sort_order, name, id",
    )
    .fetch_all(&mut *transaction)
    .await?;
    let categories = category_rows
        .iter()
        .map(|row| Category {
            name: row.get("name"),
            slug: row.get("slug"),
            icon: row.get("icon"),
        })
        .collect::<Vec<_>>();

    let operator_rows = sqlx::query(
        "SELECT name, slug, icon, category_name, category_brief->>'slug' AS category_slug FROM catalog_operators WHERE status AND category_visible ORDER BY sort_order, name, id",
    )
    .fetch_all(&mut *transaction)
    .await?;
    let operators = operator_rows
        .iter()
        .map(|row| Operator {
            name: row.get("name"),
            slug: row.get("slug"),
            icon: row.get("icon"),
            category_name: row.get("category_name"),
            category_slug: row
                .get::<Option<String>, _>("category_slug")
                .unwrap_or_default(),
        })
        .collect();

    let active_payment_methods: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM payment_methods m INNER JOIN payment_categories c ON c.id=m.category_id WHERE m.status='active' AND c.status='active'",
    )
    .fetch_one(&mut *transaction)
    .await?;
    let published_articles: i64 =
        sqlx::query_scalar("SELECT count(*) FROM content_articles WHERE status='published'")
            .fetch_one(&mut *transaction)
            .await?;

    let (brand, title, description) = load_branding(&mut transaction).await?;
    let footer_snapshot=sqlx::query("SELECT revision,(SELECT COALESCE(jsonb_object_agg(key,value),'{}'::jsonb) FROM site_settings WHERE key=ANY($1::text[])) AS settings FROM content_revisions WHERE domain='settings'").bind(&["footerText","termsUrl","privacyUrl"] as &[&str]).fetch_one(&mut *transaction).await?;
    let footer_settings: serde_json::Value = footer_snapshot.get("settings");
    let footer_text = footer_settings
        .get("footerText")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let terms_url = footer_settings
        .get("termsUrl")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let privacy_url = footer_settings
        .get("privacyUrl")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let selected_category = query
        .get("category")
        .filter(|value| categories.iter().any(|category| &category.slug == *value))
        .cloned();
    let search = bounded_query(query.get("search"));

    transaction.commit().await?;
    Ok(HomePage {
        brand,
        title,
        description,
        categories,
        operators,
        active_payment_methods: active_payment_methods as usize,
        active_sliders: sliders.len(),
        sliders,
        published_articles: published_articles as usize,
        selected_category,
        search,
        footer_text,
        terms_url,
        privacy_url,
    })
}

async fn load_products(
    pool: &PgPool,
    query: &HashMap<String, String>,
) -> Result<ProductsPage, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *transaction)
        .await?;

    let category_rows = sqlx::query(
        "SELECT id, name, slug, icon FROM catalog_categories WHERE status OR is_active ORDER BY sort_order, name, id",
    )
    .fetch_all(&mut *transaction)
    .await?;
    let categories = category_rows
        .iter()
        .map(|row| Category {
            name: row.get("name"),
            slug: row.get("slug"),
            icon: row.get("icon"),
        })
        .collect::<Vec<_>>();
    let selected_category = query
        .get("category")
        .filter(|slug| categories.iter().any(|category| &category.slug == *slug))
        .cloned();
    let search = bounded_query(query.get("search"));
    let page_number = query
        .get("page")
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(1)
        .min(1_000_000);
    let offset = (page_number - 1).saturating_mul(PAGE_SIZE);
    let search_pattern = search
        .as_deref()
        .map(|value| format!("%{}%", escape_like(value)));

    let total_products: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM products p LEFT JOIN catalog_categories c ON c.id=p.category_id LEFT JOIN catalog_operators o ON o.id=p.operator_id LEFT JOIN catalog_product_types t ON t.id=p.product_type_id WHERE p.status AND (p.category_id IS NULL OR (c.status OR c.is_active)) AND (p.operator_id IS NULL OR (o.status AND o.category_visible)) AND (p.product_type_id IS NULL OR (t.status AND t.parents_visible)) AND ($1::text IS NULL OR p.category_id=(SELECT id FROM categories WHERE slug=$1) OR (p.category_id IS NULL AND lower(p.category)=lower((SELECT name FROM categories WHERE slug=$1)))) AND ($2::text IS NULL OR p.name ILIKE $2 OR p.code ILIKE $2 OR p.brand ILIKE $2)",
    )
    .bind(selected_category.as_deref())
    .bind(search_pattern.as_deref())
    .fetch_one(&mut *transaction)
    .await?;

    let product_rows = sqlx::query(
        "SELECT p.code,p.name,p.category,p.brand,p.icon,p.price_basic,c.name AS category_name,c.slug AS category_slug,o.name AS operator_name,CASE WHEN t.status AND t.parents_visible THEN t.name ELSE '' END AS product_type_name,CASE WHEN t.status AND t.parents_visible THEN t.slug ELSE '' END AS product_type_slug FROM products p LEFT JOIN catalog_categories c ON c.id=p.category_id LEFT JOIN catalog_operators o ON o.id=p.operator_id LEFT JOIN catalog_product_types t ON t.id=p.product_type_id WHERE p.status AND (p.category_id IS NULL OR (c.status OR c.is_active)) AND (p.operator_id IS NULL OR (o.status AND o.category_visible)) AND (p.product_type_id IS NULL OR (t.status AND t.parents_visible)) AND ($1::text IS NULL OR p.category_id=(SELECT id FROM categories WHERE slug=$1) OR (p.category_id IS NULL AND lower(p.category)=lower((SELECT name FROM categories WHERE slug=$1)))) AND ($2::text IS NULL OR p.name ILIKE $2 OR p.code ILIKE $2 OR p.brand ILIKE $2) ORDER BY p.sort_order,p.created_at,p.id LIMIT $3 OFFSET $4",
    )
    .bind(selected_category.as_deref())
    .bind(search_pattern.as_deref())
    .bind(PAGE_SIZE)
    .bind(offset)
    .fetch_all(&mut *transaction)
    .await?;
    let products = product_rows
        .iter()
        .map(|row| {
            let category_name: String = row
                .try_get("category_name")
                .ok()
                .flatten()
                .unwrap_or_else(|| row.get("category"));
            CatalogProduct {
                code: row.get("code"),
                name: row.get("name"),
                category_name,
                category_slug: row
                    .try_get::<Option<String>, _>("category_slug")
                    .ok()
                    .flatten()
                    .unwrap_or_default(),
                operator_name: row
                    .try_get::<Option<String>, _>("operator_name")
                    .ok()
                    .flatten()
                    .or_else(|| row.try_get::<Option<String>, _>("brand").ok().flatten())
                    .unwrap_or_default(),
                product_type_name: row
                    .try_get::<Option<String>, _>("product_type_name")
                    .ok()
                    .flatten()
                    .unwrap_or_default(),
                icon: row
                    .try_get::<Option<String>, _>("icon")
                    .ok()
                    .flatten()
                    .unwrap_or_default(),
                product_type_slug: row.get("product_type_slug"),
                price_basic: row.get("price_basic"),
            }
        })
        .collect::<Vec<_>>();
    let (brand, _, _) = load_branding(&mut transaction).await?;
    transaction.commit().await?;
    Ok(ProductsPage {
        brand,
        categories,
        products,
        selected_category,
        search,
        page_number,
        page_count: (total_products + PAGE_SIZE - 1) / PAGE_SIZE,
        total_products,
    })
}

async fn load_branding(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
) -> Result<(String, String, String), sqlx::Error> {
    let settings = sqlx::query("SELECT key,value FROM site_settings WHERE key=ANY($1)")
        .bind(&["brand", "title", "description"])
        .fetch_all(&mut **transaction)
        .await?;
    let (mut brand, mut title, mut description) = (
        "Danayasa".to_string(),
        "Danayasa — Katalog Digital".to_string(),
        "Katalog layanan top up digital.".to_string(),
    );
    for row in settings {
        let key: String = row.get("key");
        let value: serde_json::Value = row.get("value");
        let text = value.as_str().unwrap_or_default().trim();
        if text.is_empty() {
            continue;
        }
        match key.as_str() {
            "brand" => brand = text.to_string(),
            "title" => title = text.to_string(),
            "description" => description = text.to_string(),
            _ => {}
        }
    }
    Ok((brand, title, description))
}

fn bounded_query(value: Option<&String>) -> Option<String> {
    value
        .map(|value| value.chars().take(100).collect::<String>())
        .filter(|value| !value.trim().is_empty())
}

fn escape_like(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

#[cfg(test)]
mod preview_security_tests {
    use super::*;

    fn preview_state(pool: &PgPool, port: u16) -> PreviewState {
        PreviewState {
            pool: pool.clone(),
            redis_url: "redis://127.0.0.1:1/".into(),
            redis_namespace: "webtopup:ci:identity:test:".into(),
            lookup_hash_key: [0; 32],
            port,
        }
    }

    #[test]
    fn homepage_preview_requires_explicit_fixture_connections() {
        assert!(require_fixture_urls(None, None).is_err());
        assert!(require_fixture_urls(Some("postgres://localhost/admin".into()), None).is_err());
        assert!(require_fixture_urls(
            Some("postgres://localhost/admin".into()),
            Some("redis://localhost/".into())
        )
        .is_ok());
        assert!(require_fixture_urls(None, Some("redis://localhost/".into())).is_err());
    }

    #[test]
    fn database_url_is_never_consulted_as_a_preview_database() {
        let mut values = std::collections::HashMap::from([
            ("DATABASE_URL", "postgres://localhost/customer"),
            ("HOMEPAGE_FIXTURE_REDIS_URL", "redis://localhost/"),
        ]);
        let result = fixture_urls_from_env(|key| values.remove(key).map(str::to_owned));
        assert!(result.is_err());
        assert!(values.contains_key("DATABASE_URL"));

        let mut values = std::collections::HashMap::from([
            ("DATABASE_URL", "postgres://localhost/customer"),
            ("HOMEPAGE_FIXTURE_ADMIN_URL", "postgres://localhost/admin"),
            ("HOMEPAGE_FIXTURE_REDIS_URL", "redis://localhost/"),
        ]);
        let result = fixture_urls_from_env(|key| values.remove(key).map(str::to_owned));
        assert!(result.is_ok());
        assert!(values.contains_key("DATABASE_URL"));
    }

    #[test]
    fn preview_lookup_rate_limit_keys_are_scoped_to_fixture_namespace() {
        let first = lookup_rate_limit_keys("webtopup:ci:identity:first:", "invoice-hash");
        let second = lookup_rate_limit_keys("webtopup:ci:identity:second:", "invoice-hash");
        assert!(first.0.starts_with("webtopup:ci:identity:first:"));
        assert!(first.1.starts_with("webtopup:ci:identity:first:"));
        assert_ne!(first, second);
    }

    #[test]
    fn lookup_hash_uses_the_per_run_secret() {
        let first = invoice_bucket_key(&[1; 32], "INV123").unwrap();
        let second = invoice_bucket_key(&[2; 32], "INV123").unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn lookup_only_accepts_the_exact_local_preview_origin() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:19010"),
        );
        headers.insert(
            header::REFERER,
            HeaderValue::from_static("http://127.0.0.1:19010/check-transaction"),
        );
        headers.insert(header::HOST, HeaderValue::from_static("127.0.0.1:19010"));
        assert!(valid_preview_origin(&headers, 19010));
        assert!(!valid_preview_origin(&headers, 19011));
        headers.insert(header::ORIGIN, HeaderValue::from_static("null"));
        assert!(valid_preview_origin(&headers, 19010));
        headers.insert(
            header::REFERER,
            HeaderValue::from_static("https://attacker.example/"),
        );
        assert!(!valid_preview_origin(&headers, 19010));
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://attacker.example"),
        );
        assert!(!valid_preview_origin(&headers, 19010));
        headers.remove(header::ORIGIN);
        assert!(!valid_preview_origin(&headers, 19010));
    }

    #[tokio::test]
    #[ignore = "requires explicit disposable loopback PostgreSQL admin and Redis URLs"]
    async fn type_detail_uses_public_visibility_and_sanitized_description() -> anyhow::Result<()> {
        let admin = std::env::var("HOMEPAGE_FIXTURE_ADMIN_URL")?;
        let redis = std::env::var("HOMEPAGE_FIXTURE_REDIS_URL")?;
        let fixture =
            webtopup_rust_api::identity_fixture::CatalogFixture::create(&admin, &redis).await?;
        let result = if std::env::var_os("HOMEPAGE_TEST_FORCE_CONTRACT_FAILURE").is_some() {
            Err(anyhow::anyhow!("requested contract failure before cleanup"))
        } else {
            type_detail_contract(&fixture.pool).await
        };
        let cleanup = fixture.cleanup().await;
        result?;
        cleanup?;
        anyhow::ensure!(
            std::env::var_os("HOMEPAGE_TEST_FORCE_CONTRACT_FAILURE").is_none(),
            "requested cleanup verification failure"
        );
        Ok(())
    }

    async fn type_detail_contract(pool: &PgPool) -> anyhow::Result<()> {
        let category = uuid::Uuid::new_v4();
        let category_b = uuid::Uuid::new_v4();
        let category_slug = format!("detail-{}", category.simple());
        let category_b_slug = format!("detail-b-{}", category_b.simple());
        let operator = uuid::Uuid::new_v4();
        let operator_b = uuid::Uuid::new_v4();
        let kind = uuid::Uuid::new_v4();
        let kind_b = uuid::Uuid::new_v4();
        let hidden = uuid::Uuid::new_v4();
        let mut tx = pool.begin().await?;
        sqlx::query("SET TRANSACTION READ WRITE")
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO categories(id,slug,name,category_id,icon,sort_order,status,is_active) VALUES($1,$2,$3,900001,'🎮',0,true,true)")
            .bind(category).bind(&category_slug).bind("Detail Game").execute(&mut *tx).await?;
        sqlx::query("INSERT INTO categories(id,slug,name,category_id,icon,sort_order,status,is_active) VALUES($1,$2,'Second Detail Game',900005,'🎮',1,true,true)")
            .bind(category_b).bind(&category_b_slug).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO operators(id,category_id,slug,name,operator_id,icon,status) VALUES($1,$2,$3,'Detail Operator',900002,'🎮',true)")
            .bind(operator).bind(category).bind("same-operator-slug").execute(&mut *tx).await?;
        sqlx::query("INSERT INTO operators(id,category_id,slug,name,operator_id,icon,status) VALUES($1,$2,$3,'Detail Operator B',900006,'🎮',true)")
            .bind(operator_b).bind(category_b).bind("same-operator-slug").execute(&mut *tx).await?;
        sqlx::query("INSERT INTO product_types(id,type_id,category_id,operator_id,name,slug,icon,open_time,close_time,open_24_hours,estimated_delivery,process_type,description,status) VALUES($1,900003,$2,$3,'Fixture Type','shared-type-slug','🎟','09:00','17:00',false,'Five minutes','auto','<p>Safe <strong>detail</strong></p><script>alert(1)</script><img src=x onerror=alert(1)>',true)")
            .bind(kind).bind(category).bind(operator).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO product_types(id,type_id,category_id,operator_id,name,slug,icon,open_time,close_time,open_24_hours,estimated_delivery,process_type,description,status) VALUES($1,900007,$2,$3,'Fixture Type B','shared-type-slug','🎟','09:00','17:00',false,'Five minutes','auto','<p>Safe second detail</p>',true)")
            .bind(kind_b).bind(category_b).bind(operator_b).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO product_types(id,type_id,category_id,operator_id,name,slug,status) VALUES($1,900004,$2,$3,'Hidden Type',$4,false)")
            .bind(hidden).bind(category).bind(operator).bind(format!("hidden-{}",hidden.simple())).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO products(code,name,operator_id,category_id,product_type_id,category,brand,payment_type,icon,reward_points,cost_price,price_basic,price_gold,price_platinum,vendor_name,vendor_sku,status,sort_order) VALUES($1,'Fixture Product',$2,$3,$4,'Detail Game','Detail Operator','prabayar','🎟',99001,987654,2000,1700,1200,'SECRET-VENDOR','SECRET-SKU',true,0)")
            .bind(format!("DETAIL-{}",kind.simple())).bind(operator).bind(category).bind(kind).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO content_sliders(id,name,image,link,status,lifecycle,sort_order) VALUES($1,'Visible Fixture Slider','https://image.invalid/banner.webp','/promo?source=fixture&slot=1',true,'active',0),($2,'Hidden Fixture Slider','https://image.invalid/hidden.webp','/hidden',false,'active',1)").bind(uuid::Uuid::new_v4()).bind(uuid::Uuid::new_v4()).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO content_articles(id,title,slug,excerpt,content,category,status,image) VALUES($1,'Visible Fixture Article','visible-fixture','Published excerpt <safe>','<p>Not rendered</p>','News','published','https://image.invalid/article.webp'),($2,'Draft Fixture Article','draft-fixture','Draft excerpt','<script>unsafe</script>','Drafts','draft','https://image.invalid/draft.webp')").bind(uuid::Uuid::new_v4()).bind(uuid::Uuid::new_v4()).execute(&mut *tx).await?;
        let active_sale = uuid::Uuid::new_v4();
        let sold_out_sale = uuid::Uuid::new_v4();
        let future_sale = uuid::Uuid::new_v4();
        sqlx::query("INSERT INTO content_flash_sales(id,name,start_date,end_date,is_active) VALUES($1,'Active Fixture Promo',now()-interval '1 day',now()+interval '1 day',true),($2,'Sold Out Fixture Promo',now()-interval '1 day',now()+interval '1 day',true),($3,'Future Fixture Promo',now()+interval '1 day',now()+interval '2 days',true)").bind(active_sale).bind(sold_out_sale).bind(future_sale).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO content_flash_products(flash_sale_id,product_id,discount_type,discount_value,stock,sold_count) VALUES($1,(SELECT id FROM products WHERE code=$4),'percentage',25,5,0),($2,(SELECT id FROM products WHERE code=$4),'fixed',500,1,1),($3,(SELECT id FROM products WHERE code=$4),'fixed',100,5,0)").bind(active_sale).bind(sold_out_sale).bind(future_sale).bind(format!("DETAIL-{}",kind.simple())).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO payment_categories(id,name,slug,icon,sort_order,status) VALUES($1,'Visible Fixture Bank','visible-fixture-bank','🏦',1,'active'),($2,'Hidden Fixture Bank','hidden-fixture-bank','🏦',2,'inactive')").bind(uuid::Uuid::new_v4()).bind(uuid::Uuid::new_v4()).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO rewards(name,description,points_required,stock,image_url,category,status) VALUES('Visible Fixture Gift','Reward <safe>',250,8,'https://image.invalid/reward.webp','Merch',true),('Hidden Fixture Gift','Hidden reward',50,1,'https://image.invalid/hidden.webp','Hidden',false)").execute(&mut *tx).await?;
        let visible_slug = "shared-type-slug".to_owned();
        let hidden_slug = format!("hidden-{}", hidden.simple());
        sqlx::query("INSERT INTO site_settings(key,value) VALUES('footerText',to_jsonb('Fixture footer <safe>'::text)),('termsUrl',to_jsonb('/terms-fixture'::text)),('privacyUrl',to_jsonb('https://privacy.example/fixture'::text)) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value").execute(&mut *tx).await?;
        tx.commit().await?;

        let visible = product_type_detail_from_pool(pool, &kind.to_string(), None, None).await;
        anyhow::ensure!(
            visible.status() == StatusCode::OK,
            "visible UUID detail returned {}",
            visible.status()
        );
        let bytes = axum::body::to_bytes(visible.into_body(), 65536).await?;
        let html = String::from_utf8(bytes.to_vec())?;
        anyhow::ensure!(
            html.contains("Safe <strong>detail</strong>"),
            "detail description missing or sanitized incorrectly"
        );
        let detail = article_detail_from_pool(pool, "visible-fixture").await;
        anyhow::ensure!(
            detail.status() == StatusCode::OK,
            "published article detail not found"
        );
        let detail_bytes = axum::body::to_bytes(detail.into_body(), 65536).await?;
        let detail_html = String::from_utf8(detail_bytes.to_vec())?;
        anyhow::ensure!(
            detail_html.contains("<p>Not rendered</p>")
                && !detail_html.contains("<script")
                && !detail_html.contains("image.invalid"),
            "article detail sanitizer exposed unsafe content or image data"
        );
        anyhow::ensure!(
            article_detail_from_pool(pool, "draft-fixture")
                .await
                .status()
                == StatusCode::NOT_FOUND,
            "draft article detail was public"
        );
        anyhow::ensure!(
            article_detail_from_pool(pool, "missing").await.status() == StatusCode::NOT_FOUND,
            "missing article detail was not concealed"
        );
        anyhow::ensure!(
            !html.contains("<script")
                && !html.contains("onerror")
                && !html.contains("SECRET-VENDOR")
                && !html.contains("SECRET-SKU")
                && !html.contains("987654")
                && !html.contains("1200")
                && !html.contains("Beli sekarang"),
            "detail response exposed unsafe or non-public fields"
        );
        let scoped_a = product_type_detail_from_pool(
            pool,
            &visible_slug,
            Some(&category_slug),
            Some("same-operator-slug"),
        )
        .await;
        anyhow::ensure!(
            scoped_a.status() == StatusCode::OK,
            "first scoped slug was not found"
        );
        let scoped_a_bytes = axum::body::to_bytes(scoped_a.into_body(), 65536).await?;
        anyhow::ensure!(
            String::from_utf8(scoped_a_bytes.to_vec())?.contains("Fixture Type"),
            "first scoped slug resolved to wrong detail"
        );
        let scoped_b = product_type_detail_from_pool(
            pool,
            &visible_slug,
            Some(&category_b_slug),
            Some("same-operator-slug"),
        )
        .await;
        anyhow::ensure!(
            scoped_b.status() == StatusCode::OK,
            "second scoped slug was not found"
        );
        let scoped_b_bytes = axum::body::to_bytes(scoped_b.into_body(), 65536).await?;
        anyhow::ensure!(
            String::from_utf8(scoped_b_bytes.to_vec())?.contains("Fixture Type B"),
            "second scoped slug resolved to wrong detail"
        );
        anyhow::ensure!(
            product_type_detail_from_pool(pool, &visible_slug, None, None)
                .await
                .status()
                == StatusCode::NOT_FOUND,
            "ambiguous slug resolved without parent context"
        );
        anyhow::ensure!(
            product_type_detail_from_pool(
                pool,
                &visible_slug,
                Some(&category_slug),
                Some("other-operator")
            )
            .await
            .status()
                == StatusCode::NOT_FOUND,
            "wrong operator context resolved a product type"
        );
        anyhow::ensure!(
            product_type_detail_from_pool(
                pool,
                &hidden_slug,
                Some(&category_slug),
                Some("same-operator-slug")
            )
            .await
            .status()
                == StatusCode::NOT_FOUND,
            "hidden type was not concealed"
        );
        anyhow::ensure!(
            product_type_detail_from_pool(
                pool,
                "missing-type",
                Some(&category_slug),
                Some("same-operator-slug")
            )
            .await
            .status()
                == StatusCode::NOT_FOUND,
            "missing type was not concealed"
        );
        anyhow::ensure!(
            product_type_detail_from_pool(
                pool,
                "%2F",
                Some(&category_slug),
                Some("same-operator-slug")
            )
            .await
            .status()
                == StatusCode::NOT_FOUND,
            "invalid identifier was not concealed"
        );
        let all = load_product_types(pool, &HashMap::new()).await?;
        anyhow::ensure!(
            all.types.iter().any(|value| value.slug == visible_slug),
            "visible type absent from index"
        );
        anyhow::ensure!(
            !all.types.iter().any(|value| value.slug == hidden_slug),
            "hidden type leaked into index"
        );
        let category_slug = all
            .types
            .iter()
            .find(|value| value.slug == visible_slug)
            .map(|value| value.category_slug.clone())
            .ok_or_else(|| anyhow::anyhow!("visible type category missing"))?;
        let operator_slug = all
            .types
            .iter()
            .find(|value| value.slug == visible_slug)
            .map(|value| value.operator_slug.clone())
            .ok_or_else(|| anyhow::anyhow!("visible type operator missing"))?;
        let filtered = load_product_types(
            pool,
            &HashMap::from([
                ("category".into(), category_slug.clone()),
                ("operator".into(), operator_slug.clone()),
            ]),
        )
        .await?;
        anyhow::ensure!(
            filtered.types.len() == 1 && filtered.types[0].slug == visible_slug,
            "category/operator filter did not isolate visible type"
        );
        let invalid = load_product_types(
            pool,
            &HashMap::from([("category".into(), "missing-category".into())]),
        )
        .await?;
        anyhow::ensure!(
            invalid.selected_category.is_none(),
            "invalid category filter was accepted"
        );
        let operator_directory = load_operators(pool, &HashMap::new()).await?;
        anyhow::ensure!(
            operator_directory
                .operators
                .iter()
                .any(|item| item.name == "Detail Operator"),
            "visible operator absent from directory"
        );
        let filtered_directory = load_operators(
            pool,
            &HashMap::from([("category".into(), category_slug.clone())]),
        )
        .await?;
        anyhow::ensure!(
            filtered_directory.operators.len() == 1
                && filtered_directory.operators[0].slug == operator_slug,
            "operator category filter did not scope results"
        );
        let invalid_directory = load_operators(
            pool,
            &HashMap::from([("category".into(), "missing-category".into())]),
        )
        .await?;
        anyhow::ensure!(
            invalid_directory.category_filter_invalid
                && invalid_directory.selected_category.as_deref() == Some("missing-category")
                && invalid_directory.operators.is_empty(),
            "invalid operator category filter broadened or lost query state"
        );
        let directory_response = operators_from_pool(pool, &HashMap::new()).await;
        anyhow::ensure!(
            directory_response.status() == StatusCode::OK,
            "operator directory route unavailable"
        );
        let directory_bytes = axum::body::to_bytes(directory_response.into_body(), 65536).await?;
        let directory_html = String::from_utf8(directory_bytes.to_vec())?;
        anyhow::ensure!(
            directory_html.contains("Detail Operator") && directory_html.contains("/operators/"),
            "public operator directory omitted visible operator or detail link"
        );
        let homepage = load_homepage(pool, &HashMap::new()).await?;
        anyhow::ensure!(
            homepage.sliders.len() == 1 && homepage.sliders[0].name == "Visible Fixture Slider",
            "public slider visibility contract changed: {:?}",
            homepage
                .sliders
                .iter()
                .map(|slider| slider.name.as_str())
                .collect::<Vec<_>>()
        );
        let homepage_html = render_homepage(&homepage);
        anyhow::ensure!(
            homepage_html.contains("Visible Fixture Slider")
                && !homepage_html.contains("Hidden Fixture Slider"),
            "hidden slider appeared on preview homepage"
        );
        anyhow::ensure!(
            !homepage_html.contains("image.invalid") && !homepage_html.contains("<img"),
            "preview homepage loaded slider image data"
        );
        anyhow::ensure!(
            homepage_html.contains("Fixture footer &lt;safe&gt;"),
            "public footer text was not loaded/escaped"
        );
        anyhow::ensure!(
            homepage_html.contains("href=\"/terms-fixture\""),
            "safe local terms URL was not linked"
        );
        anyhow::ensure!(
            homepage_html.contains("https://privacy.example/fixture")
                && !homepage_html.contains("href=\"https://privacy.example/fixture\""),
            "external privacy URL was linked instead of text"
        );
        let article_page = load_articles(pool).await?;
        anyhow::ensure!(
            article_page.articles.len() == 1 && article_page.articles[0].slug == "visible-fixture",
            "published article list included a draft or omitted the published row"
        );
        let article_html = render_articles(&article_page);
        anyhow::ensure!(
            article_html.contains("Visible Fixture Article")
                && !article_html.contains("Draft Fixture Article"),
            "draft article appeared in public preview"
        );
        let flash = load_flash_sales(pool).await?;
        anyhow::ensure!(
            flash.sales.len() == 1 && flash.sales[0].name == "Active Fixture Promo",
            "inactive, future, or sold-out flash sale leaked"
        );
        anyhow::ensure!(
            flash.sales[0].products.len() == 1
                && flash.sales[0].products[0].base_price == 2000
                && flash.sales[0].products[0].offer_price == 1500,
            "flash discount calculation or visible product projection is incorrect"
        );
        let operator_slug = homepage
            .operators
            .iter()
            .find(|item| item.name == "Detail Operator")
            .map(|item| item.slug.clone())
            .ok_or_else(|| anyhow::anyhow!("visible fixture operator missing"))?;
        let operator_response =
            operator_detail_from_pool(pool, &operator_slug, Some(&category_slug)).await;
        anyhow::ensure!(
            operator_response.status() == StatusCode::OK,
            "visible operator detail not found"
        );
        let operator_bytes = axum::body::to_bytes(operator_response.into_body(), 65536).await?;
        let operator_html = String::from_utf8(operator_bytes.to_vec())?;
        anyhow::ensure!(
            operator_html.contains("Detail Operator")
                && operator_html.contains("Detail Game")
                && !operator_html.contains("serverOptions")
                && !operator_html.contains("instructionImage")
                && !operator_html.contains("validationType"),
            "operator detail exposed validation configuration"
        );
        anyhow::ensure!(
            operator_detail_from_pool(pool, "missing-operator", Some(&category_slug))
                .await
                .status()
                == StatusCode::NOT_FOUND,
            "missing operator slug was not concealed"
        );
        anyhow::ensure!(
            operator_detail_from_pool(pool, "same-operator-slug", None)
                .await
                .status()
                == StatusCode::NOT_FOUND,
            "operator slug resolved without category context"
        );
        let operator_a =
            operator_detail_from_pool(pool, "same-operator-slug", Some(&category_slug)).await;
        let operator_b =
            operator_detail_from_pool(pool, "same-operator-slug", Some(&category_b_slug)).await;
        anyhow::ensure!(
            operator_a.status() == StatusCode::OK,
            "first scoped operator not found"
        );
        anyhow::ensure!(
            operator_b.status() == StatusCode::OK,
            "second scoped operator not found"
        );
        let operator_a_html = String::from_utf8(
            axum::body::to_bytes(operator_a.into_body(), 65536)
                .await?
                .to_vec(),
        )?;
        let operator_b_html = String::from_utf8(
            axum::body::to_bytes(operator_b.into_body(), 65536)
                .await?
                .to_vec(),
        )?;
        anyhow::ensure!(
            operator_a_html.contains("Detail Operator")
                && !operator_a_html.contains("Detail Operator B"),
            "first category resolved the wrong operator"
        );
        anyhow::ensure!(
            operator_b_html.contains("Detail Operator B"),
            "second category resolved the wrong operator"
        );
        let flash_html = render_flash_sales(&flash);
        anyhow::ensure!(
            !flash_html.contains("stock")
                && !flash_html.contains("soldCount")
                && !flash_html.contains("image.invalid")
                && !flash_html.contains("Beli sekarang"),
            "flash preview exposed private/operational fields or action"
        );
        anyhow::ensure!(
            article_html.contains("Published excerpt &lt;safe&gt;")
                && !article_html.contains("Not rendered")
                && !article_html.contains("unsafe")
                && !article_html.contains("image.invalid"),
            "article preview leaked raw HTML or image fields"
        );
        let payment_categories = load_payment_categories(pool).await?;
        anyhow::ensure!(
            payment_categories.categories.len() == 1
                && payment_categories.categories[0].name == "Visible Fixture Bank",
            "inactive payment category leaked"
        );
        let payment_html = render_payment_categories(&payment_categories);
        anyhow::ensure!(
            payment_html.contains("Visible Fixture Bank")
                && !payment_html.contains("Hidden Fixture Bank")
                && !payment_html.contains("accountNumber")
                && !payment_html.contains("accountName"),
            "payment category preview exposed hidden or method details"
        );
        let rewards = load_rewards(pool).await?;
        anyhow::ensure!(
            rewards.rewards.len() == 1 && rewards.rewards[0].name == "Visible Fixture Gift",
            "inactive reward leaked or public reward omitted"
        );
        let rewards_html = render_rewards(&rewards);
        anyhow::ensure!(
            rewards_html.contains("Reward &lt;safe&gt;")
                && rewards_html.contains("250 poin")
                && !rewards_html.contains("Hidden Fixture Gift")
                && !rewards_html.contains("image.invalid")
                && !rewards_html.contains("stock"),
            "reward preview exposed inactive or non-public fields"
        );
        let visible_reward: i64 =
            sqlx::query_scalar("SELECT id FROM rewards WHERE name='Visible Fixture Gift'")
                .fetch_one(pool)
                .await?;
        let hidden_reward: i64 =
            sqlx::query_scalar("SELECT id FROM rewards WHERE name='Hidden Fixture Gift'")
                .fetch_one(pool)
                .await?;
        let detail = reward_detail_from_pool(pool, &visible_reward.to_string()).await;
        anyhow::ensure!(
            detail.status() == StatusCode::OK,
            "active reward detail missing"
        );
        let bytes = axum::body::to_bytes(detail.into_body(), 65536).await?;
        let html = String::from_utf8(bytes.to_vec())?;
        anyhow::ensure!(
            html.contains("Reward &lt;safe&gt;")
                && html.contains("250 poin")
                && !html.contains("image.invalid")
                && !html.contains("stock"),
            "reward detail exposed non-public fields"
        );
        anyhow::ensure!(
            reward_detail_from_pool(pool, &hidden_reward.to_string())
                .await
                .status()
                == StatusCode::NOT_FOUND,
            "inactive reward detail was public"
        );
        anyhow::ensure!(
            reward_detail_from_pool(pool, "not-an-id").await.status() == StatusCode::NOT_FOUND,
            "invalid reward id was not concealed"
        );
        Ok(())
    }

    async fn reward_detail_from_pool(pool: &PgPool, id: &str) -> Response {
        reward_detail(State(preview_state(pool, 19010)), Path(id.to_owned())).await
    }
    async fn operator_detail_from_pool(
        pool: &PgPool,
        slug: &str,
        category: Option<&str>,
    ) -> Response {
        operator_detail(
            State(preview_state(pool, 19010)),
            Path(slug.to_owned()),
            Query(
                category
                    .map(|category| HashMap::from([("category".to_owned(), category.to_owned())]))
                    .unwrap_or_default(),
            ),
        )
        .await
    }
    async fn operators_from_pool(pool: &PgPool, query: &HashMap<String, String>) -> Response {
        operators(State(preview_state(pool, 19010)), Query(query.clone())).await
    }
    async fn product_type_detail_from_pool(
        pool: &PgPool,
        identifier: &str,
        category: Option<&str>,
        operator: Option<&str>,
    ) -> Response {
        let query = match (category, operator) {
            (Some(category), Some(operator)) => HashMap::from([
                ("category".to_owned(), category.to_owned()),
                ("operator".to_owned(), operator.to_owned()),
            ]),
            _ => HashMap::new(),
        };
        product_type_detail(
            State(preview_state(pool, 19010)),
            Path(identifier.to_owned()),
            Query(query),
        )
        .await
    }
    async fn article_detail_from_pool(pool: &PgPool, slug: &str) -> Response {
        article_detail(State(preview_state(pool, 19010)), Path(slug.to_owned())).await
    }
}
