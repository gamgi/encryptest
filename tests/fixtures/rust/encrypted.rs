#[test]
fn encrypted_with_note() {
    /* encrv0.1e3 - see README.md
    YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBq
    ZmFrZSBwYXlsb2Fk
    */
}

mod tests {
    #[test]
    fn encrypted_without_note() {
        /* encrv0.1e1
        ZmFrZSBwYXlsb2Fk
        */
    }

    #[test]
    fn comment_without_marker() {
        /* not encrypted */
    }

    #[test]
    fn marker_and_code() {
        /* encrv0.1e1
        ZmFrZSBwYXlsb2Fk
        */
        assert!(true);
    }

    #[test]
    fn two_comments() {
        /* encrv0.1e1 */ /* ZmFrZSBwYXlsb2Fk */
    }

    #[test]
    #[should_panic(expected = "overflow")]
    fn encrypted_should_panic() {
        /* encrv0.1e1
        ZmFrZSBwYXlsb2Fk
        */
        panic!("test encrypted: {}", "overflow");
    }

    #[test]
    fn panic_without_should_panic() {
        /* encrv0.1e1
        ZmFrZSBwYXlsb2Fk
        */
        panic!("test encrypted");
    }
}
