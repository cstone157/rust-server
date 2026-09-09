use rust_server::auth::generate_totp_secret;
use rust_server::auth::verify_totp_token;
use rust_server::auth::generate_qr_code_svg;

#[test]
fn test_generate_totp_secret() {
    let secret = generate_totp_secret();
    assert!(!secret.is_empty());
    // Base32 encoding only contains A-Z and 2-7
    assert!(secret.chars().all(|c| c.is_ascii_uppercase() || ("2".le(&c) && c.le(&"7"))));
}

#[test]
fn test_verify_totp_token_with_valid_code() {
    let secret = generate_totp_secret();
    // Generate current TOTP code
    let decoded = otpauth::Secret::from_base32(&secret);
    let mut totp = otpauth::totp::TOTP::from_bytes(decoded.as_bytes()).unwrap();
    totp.algorithm = otpauth::Algorithm::SHA1;
    totp.digits = otpauth::Digits::Six;
    totp.period = 30;

    let valid_token = totp.generate_current().unwrap();

    assert!(verify_totp_token(&secret, &valid_token).unwrap());
}

#[test]
fn test_verify_totp_token_with_invalid_code() {
    let secret = generate_totp_secret();
    assert!(!verify_totp_token(&secret, "000000").unwrap());
}

#[test]
fn test_generate_qr_code_svg() {
    let secret = generate_totp_secret();
    let svg = generate_qr_code_svg(&secret, "MediaServer", "user@example.com").unwrap();
    assert!(svg.contains("<svg"));
    assert!(svg.contains("otpauth://totp/MediaServer:user%40example.com"));
}
