pub fn add(a: u32, b: u32) -> u32 {
    a + b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds() {
        /* encryptest 1e1 - encrypted test
        YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBiTVh6cjNEaXNtalhuaHla
        Z09ReWdnYVBPbU8waFVCbCt5K2ROK05DdzF3CjdPbVVBaDRoWnpDZzcyTENZYXJu
        cy9KY1Y3OE1qYTYvdmdNNXJYeHhhYjgKLT4gJGomLWdyZWFzZSApPT9xcWUgKFZP
        ayA2IDdQUnYKSFdkVXVBCi0tLSBMN2NUTnRFeC9ON1hHVFZSaU0yQm5BVlJrYlZV
        QWdTRlFaL1ZwaUdDY2Y0Cjj1ow1cS7XXqQ9MCXDRc/BXMEB8BfbpKBMGwtYzlCuf
        eUjHVZtz/V+ZX8Io1fsFRzb82lxrJQMpl2jU2EUjl6mgFSx8n1EY
        */
    }

    #[test]
    #[should_panic]
    fn overflows() {
        /* encryptest 1e1 - encrypted test
        YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSB0b055cE1LKzNENk9POXdl
        SHZPVU90ZG44QnNlcFovZ1N3N0xjT1lsYVRFCkw5TjZ6VWkxWHBPNlFsU3BxS0Jt
        cjlwTUpld2g5bTFBcEQ0MUpDUFY1TUEKLT4gUT4wIS1ncmVhc2UgP3NFUiwnCkVY
        bVBsYVRLa1JmQ0paanJxUlRXWXA4bkREVXJLT3JOd080bm9qUWhzYUpVNkE0K2l3
        SXhFYnBrYXdlOE5CYzIKSmtPeU9RcVR1TVpSL3VBWkFYVFpuNlFQNk1DUTdBCi0t
        LSBYUy9zaEtaaFJjV1pJUTNHbU5Tb09XWUVRbTJ4bXoyZFVHMjFJNWhxODBzCvpF
        kMreapYxNVoPZTK7736+a5d6SQdZw/yZH0qkt0K8O9dNXCkQGEn6Cf2EkF490mHJ
        ncnV/jbyAyXRrKVknw==
        */
        panic!("test encrypted");
    }
}
