"""Exercise AppKit on a private pasteboard, never the user's general clipboard."""
import unittest

from maapetit.agent.mac.star_clipboard import AppKit, MacTextClipboard
from maapetit.agent.star_clipboard import ClipboardNotice


@unittest.skipIf(AppKit is None, "requires macOS PyObjC")
class StarPasteboardTests(unittest.TestCase):
    def setUp(self) -> None:
        self.board = AppKit.NSPasteboard.pasteboardWithUniqueName()
        self.addCleanup(self.board.releaseGlobally)
        self.clip = MacTextClipboard(self.board)
        self.code = "ABCD1234"

    def test_empty_and_cancelled(self) -> None:
        with self.clip.borrow(self.code):
            self.assertEqual(self.clip.snapshot(expected=self.code), self.code)
        self.assertIsNone(self.clip.snapshot(expected=self.code))
        self.board.setString_forType_("中文🌟", AppKit.NSPasteboardTypeString)
        with self.assertRaises(InterruptedError), self.clip.borrow(self.code):
            raise InterruptedError
        self.assertEqual(self.board.stringForType_(AppKit.NSPasteboardTypeString), "中文🌟")

    def test_new_copy_wins(self) -> None:
        for value in ("new", self.code):
            self.board.clearContents()
            with self.clip.borrow(self.code):
                self.board.clearContents()
                self.board.setString_forType_(value, AppKit.NSPasteboardTypeString)
            self.assertEqual(self.board.stringForType_(AppKit.NSPasteboardTypeString), value)

    def test_preserve_rich_content(self) -> None:
        self.board.setString_forType_("other", AppKit.NSPasteboardTypeString)
        self.board.setString_forType_("<b>other</b>", AppKit.NSPasteboardTypeHTML)
        before = self.board.changeCount()
        with self.assertRaises(ClipboardNotice), self.clip.borrow(self.code):
            self.fail("unexpected write")
        self.assertEqual(self.board.changeCount(), before)

    def test_existing_code_is_read_only(self) -> None:
        self.board.setString_forType_(self.code, AppKit.NSPasteboardTypeString)
        before = self.board.changeCount()
        with self.clip.borrow(self.code):
            self.assertEqual(self.board.changeCount(), before)
        self.assertEqual(self.board.changeCount(), before)
