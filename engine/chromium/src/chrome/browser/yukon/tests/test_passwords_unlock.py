import pathlib
import re
import unittest


SOURCE = pathlib.Path(__file__).resolve().parents[1] / "ac_passwords.cc"


class UnlockPasswords(unittest.TestCase):
    def test_explicit_unlock_needs_a_fresh_answer_even_with_no_passwords(self):
        body = SOURCE.read_text().split("AC_PROFILE_CALL(ac_passwords_unlock) {", 1)[1].split("\n}", 1)[0]
        self.assertNotIn("WithList(", body)
        self.assertNotIn("GetSavedPasswordsList(", body)
        self.assertRegex(body, r"yukon::Reauthenticate\([^;]+base::TimeDelta\(\),")
        self.assertEqual(re.findall(r'\.Set\("unlocked", ([^)]+)\)', body), ["unlocked"])
        self.assertRegex(body, r"Reply reply, bool unlocked\)\s*\{\s*reply\.Send\(")


if __name__ == "__main__":
    unittest.main()
