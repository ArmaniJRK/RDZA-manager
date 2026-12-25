import unittest

from transform import package_summary


class PackageSummaryTests(unittest.TestCase):
    def test_summary(self):
        self.assertEqual(package_summary("openssl", "3.2.1"), "COLA package openssl (3.2.1)")

    def test_rejects_empty_fields(self):
        with self.assertRaises(ValueError):
            package_summary("", "1.0")

    def test_rejects_control_characters(self):
        with self.assertRaises(ValueError):
            package_summary("bad\nname", "1.0")


if __name__ == "__main__":
    unittest.main()
