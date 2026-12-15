use serde_json::Value;

const TARGET_EMPTY: &str = "Tujuan wajib diisi.";
const TARGET_TOO_LONG: &str = "Tujuan maksimal 120 karakter.";
const TARGET_CONTROL: &str = "Tujuan tidak boleh berisi karakter kontrol.";
const PHONE_TARGET_INVALID: &str =
    "Nomor tujuan harus berupa nomor HP Indonesia yang valid (10–15 digit).";
const GAME_ID_INVALID: &str = "ID akun harus terdiri dari 5–20 digit.";
const NUMERIC_ID_INVALID: &str = "ID akun harus terdiri dari digit ASCII.";
const EMAIL_INVALID: &str = "Masukkan alamat email yang valid.";
const ZONE_INVALID: &str = "Zone ID harus terdiri dari 1–10 digit.";
const SECONDARY_REQUIRED: &str = "ID server atau zona wajib diisi.";
const WHATSAPP_INVALID: &str = "Masukkan nomor WhatsApp Indonesia yang valid (10–15 digit).";
const CHECKOUT_MAX_PHONE_LENGTH: usize = 32;
const CHECKOUT_MAX_TARGET_LENGTH: usize = 120;

pub(crate) struct OperatorInputRules<'a> {
    pub(crate) validation_type: &'a str,
    pub(crate) user_id_type: &'a str,
    pub(crate) has_server_id: bool,
}

pub(crate) fn validate_checkout_target(
    value: &str,
    validation: &Value,
    operator: Option<&OperatorInputRules>,
    secondary_target: &str,
) -> Result<String, &'static str> {
    let target = value.trim();
    if target.is_empty() {
        return Err(TARGET_EMPTY);
    }
    if target.chars().count() > CHECKOUT_MAX_TARGET_LENGTH {
        return Err(TARGET_TOO_LONG);
    }
    if target.chars().any(char::is_control) {
        return Err(TARGET_CONTROL);
    }

    let validation_enabled = validation
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let validation_type = match validation.get("type").and_then(Value::as_str) {
        Some("operator") if validation_enabled => "operator",
        Some("nickname") if validation_enabled => validation
            .get("game")
            .and_then(Value::as_str)
            .unwrap_or("none"),
        _ => operator
            .map(|rules| rules.validation_type)
            .unwrap_or("none"),
    };

    if matches!(validation_type, "freefire" | "mobilelegends") {
        if !ascii_digits_in_range(target, 5, 20) {
            return Err(GAME_ID_INVALID);
        }
    } else if let Some(rules) = operator.filter(|_| validation_type != "operator") {
        match rules.user_id_type {
            "number" if !target.bytes().all(|b| b.is_ascii_digit()) => {
                return Err(NUMERIC_ID_INVALID)
            }
            "email" if !valid_email(target) => return Err(EMAIL_INVALID),
            _ => {}
        }
    }

    let secondary_label = validation
        .get("secondaryTargetLabel")
        .and_then(Value::as_str)
        .unwrap_or("");
    let requires_secondary = (validation_enabled && !secondary_label.is_empty())
        || validation_type == "mobilelegends"
        || operator.is_some_and(|rules| rules.has_server_id);
    if requires_secondary {
        let secondary = secondary_target.trim();
        if secondary.is_empty() {
            return Err(SECONDARY_REQUIRED);
        }
        if secondary.chars().count() > CHECKOUT_MAX_TARGET_LENGTH {
            return Err(TARGET_TOO_LONG);
        }
        if secondary.chars().any(char::is_control) {
            return Err(TARGET_CONTROL);
        }
        if validation_type == "mobilelegends" && !ascii_digits_in_range(secondary, 1, 10) {
            return Err(ZONE_INVALID);
        }
    }
    if validation_type == "operator" {
        normalize_checkout_whatsapp(target).map_err(|_| PHONE_TARGET_INVALID)
    } else {
        Ok(target.to_owned())
    }
}

pub(crate) fn normalize_checkout_whatsapp(value: &str) -> Result<String, &'static str> {
    static PHONE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"^(?:\+62[ -]?)?(?:[0-9]|\([0-9]+\))(?:[ -]?(?:[0-9]|\([0-9]+\)))*$")
            .unwrap()
    });
    let value = value.trim();
    if value.len() > CHECKOUT_MAX_PHONE_LENGTH || !PHONE.is_match(value) {
        return Err(WHATSAPP_INVALID);
    }
    let mut digits: String = value.chars().filter(char::is_ascii_digit).collect();
    if digits.starts_with("62") {
        digits.replace_range(..2, "0");
    } else if digits.starts_with('8') {
        digits.insert(0, '0');
    }
    if !digits.starts_with("08") || !(10..=15).contains(&digits.len()) {
        return Err(WHATSAPP_INVALID);
    }
    Ok(digits)
}

fn ascii_digits_in_range(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn valid_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !value.chars().any(char::is_whitespace)
        && !domain.contains('@')
        && domain
            .split_once('.')
            .is_some_and(|(name, suffix)| !name.is_empty() && !suffix.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn operator<'a>(validation_type: &'a str, user_id_type: &'a str) -> OperatorInputRules<'a> {
        OperatorInputRules {
            validation_type,
            user_id_type,
            has_server_id: false,
        }
    }

    #[test]
    fn phone_labeled_operator_rejects_short_target_and_accepts_indonesian_mobile() {
        let rules = operator("operator", "number");
        assert_eq!(
            validate_checkout_target("1", &json!({}), Some(&rules), ""),
            Err("Nomor tujuan harus berupa nomor HP Indonesia yang valid (10–15 digit).")
        );
        for input in [
            "081234567890",
            "+62 (812) 3456-7890",
            "6281234567890",
            "81234567890",
        ] {
            assert_eq!(
                validate_checkout_target(input, &json!({}), Some(&rules), ""),
                Ok("081234567890".into())
            );
        }
        assert_eq!(
            validate_checkout_target(
                "+62 812-3456-7890",
                &json!({"enabled": true, "type": "operator"}),
                None,
                ""
            ),
            Ok("081234567890".into())
        );
    }

    #[test]
    fn game_ids_must_be_ascii_digits_with_provider_length_bounds() {
        let validation = json!({"enabled":true,"type":"nickname","game":"freefire"});
        assert_eq!(
            validate_checkout_target("1234", &validation, None, ""),
            Err("ID akun harus terdiri dari 5–20 digit.")
        );
        assert_eq!(
            validate_checkout_target("abcde", &validation, None, ""),
            Err("ID akun harus terdiri dari 5–20 digit.")
        );
        assert_eq!(
            validate_checkout_target("81234567890", &validation, None, ""),
            Ok("81234567890".into())
        );
        assert_eq!(
            validate_checkout_target(&"1".repeat(21), &validation, None, ""),
            Err("ID akun harus terdiri dari 5–20 digit.")
        );
    }

    #[test]
    fn generic_numeric_email_and_text_targets_follow_operator_type() {
        let numeric = operator("none", "number");
        assert_eq!(
            validate_checkout_target("1", &json!({}), Some(&numeric), ""),
            Ok("1".into())
        );
        assert_eq!(
            validate_checkout_target(" 00812345 ", &json!({}), Some(&numeric), ""),
            Ok("00812345".into())
        );
        let email = operator("none", "email");
        assert_eq!(
            validate_checkout_target("not-an-email", &json!({}), Some(&email), ""),
            Err("Masukkan alamat email yang valid.")
        );
        assert_eq!(
            validate_checkout_target("user@example.com", &json!({}), Some(&email), ""),
            Ok("user@example.com".into())
        );
        let text = operator("none", "text");
        assert_eq!(
            validate_checkout_target("Kode-A7", &json!({}), Some(&text), ""),
            Ok("Kode-A7".into())
        );
    }

    #[test]
    fn mobile_legends_requires_zone_even_with_operator_only_metadata() {
        let rules = operator("mobilelegends", "number");
        for zone in ["", "abc", "12345678901"] {
            assert!(validate_checkout_target("12345", &json!({}), Some(&rules), zone).is_err());
        }
        assert!(validate_checkout_target("12345", &json!({}), Some(&rules), "1234567890").is_ok());
    }

    #[test]
    fn target_rejects_empty_control_and_oversized_values() {
        assert_eq!(
            validate_checkout_target("  ", &json!({}), None, ""),
            Err("Tujuan wajib diisi.")
        );
        assert_eq!(
            validate_checkout_target("player\n1", &json!({}), None, ""),
            Err("Tujuan tidak boleh berisi karakter kontrol.")
        );
        assert_eq!(
            validate_checkout_target(&"x".repeat(121), &json!({}), None, ""),
            Err("Tujuan maksimal 120 karakter.")
        );
    }

    #[test]
    fn whatsapp_accepts_formatted_indonesian_mobile_and_rejects_invalid_text() {
        assert_eq!(
            normalize_checkout_whatsapp("+62 (812) 3456-7890"),
            Ok("081234567890".into())
        );
        assert_eq!(
            normalize_checkout_whatsapp("081234567890"),
            Ok("081234567890".into())
        );
        for invalid in [
            "",
            "abc081234567890",
            "12345678",
            "081234567",
            "+62081234567890",
            "+62 (812 3456-7890",
            "(812) 3456-7890-",
        ] {
            assert_eq!(
                normalize_checkout_whatsapp(invalid),
                Err("Masukkan nomor WhatsApp Indonesia yang valid (10–15 digit)."),
                "{invalid:?}"
            );
        }
    }
}
