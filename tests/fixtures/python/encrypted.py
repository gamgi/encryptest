def test_encrypted_with_note():
    """encrv0.1e3 - see README.md
    YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBq
    ZmFrZSBwYXlsb2Fk
    """
    pass


class TestEncrypted:
    def test_encrypted_without_note(self):
        """encrv0.1e1
        ZmFrZSBwYXlsb2Fk
        """
        pass

    def test_string_without_marker(self):
        """not encrypted"""
        pass

    def test_marker_and_code(self):
        """encrv0.1e1
        ZmFrZSBwYXlsb2Fk
        """
        assert True

    def test_two_strings(self):
        """encrv0.1e1""" """ZmFrZSBwYXlsb2Fk"""
        pass

    def test_no_pass(self):
        """encrv0.1e1
        ZmFrZSBwYXlsb2Fk
        """
