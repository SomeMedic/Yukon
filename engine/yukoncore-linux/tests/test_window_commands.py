import unittest
from support import REPO, LINUX, DESKTOP, run_ok_program


class WindowCommandsTests(unittest.TestCase):
    def test_edit_actions_parse_exactly_and_full_screen_reports_the_state_it_is_going_to(self):
        run_ok_program(self, 'window_commands_test.cc')

    def test_the_edit_names_are_the_macs_standard_selectors(self):
        catalog = (REPO / 'crates/yukon-state/src/commands.rs').read_text()
        core = (DESKTOP / 'ac_desktop_window_commands.h').read_text()
        for name in ('undo', 'redo', 'cut', 'copy', 'paste', 'pasteAndMatchStyle', 'selectAll'):
            self.assertIn(f'"std:{name}:"', catalog)
            self.assertIn(f'{{"{name}", EditAction::', core)
        self.assertIn('"std:toggleFullScreen:"', catalog)

    def test_an_edit_command_acts_on_the_claimed_tab_and_refuses_an_unknown_action(self):
        host = (LINUX / 'ac_linux_host.cc').read_text()
        command = host[host.index('void ShellHostView::TabCommand('):]
        claimed = command.index('TabBinding* binding = ClaimedBinding(args);')
        edit = command.index('} else if (command == yukon::desktop_commands::kEditCommand) {')
        self.assertLess(claimed, edit)
        body = command[edit:command.index('} else if (command == "resolveUnresponsive") {')]
        self.assertLess(body.index('if (!action) return std::move(done).Run(false,'), body.index('switch (*action)'))
        for call in ('Undo', 'Redo', 'Cut', 'Copy', 'Paste', 'PasteAndMatchStyle', 'SelectAll'):
            self.assertEqual(body.count(f'contents->{call}();'), 1)
        self.assertNotIn('default:', body)

    def test_full_screen_toggles_a_browser_window_the_caller_reaches_and_answers_the_new_state(self):
        host = (LINUX / 'ac_linux_host.cc').read_text()
        route = host[host.index('if (method == "YukonShell.windowFrame" || method == "YukonShell.closeWindow" ||'):]
        self.assertLess(route.index('method == yukon::desktop_commands::kToggleFullScreenCall ||'), route.index('ShellHostView* target = nullptr;'))
        self.assertLess(route.index(': Reaches(host))) target = host;'), route.index('} else if (method == yukon::desktop_commands::kToggleFullScreenCall) {'))
        body = route[route.index('} else if (method == yukon::desktop_commands::kToggleFullScreenCall) {'):]
        body = body[:body.index('} else if (method == "YukonShell.focusWindow") {')]
        self.assertIn('target->is_utility() ? nullptr : ExclusiveAccessManager::From(target->browser())', body)
        self.assertLess(body.index('if (!widget || !access) return std::move(done).Run(false,'), body.index('ToggleBrowserFullscreenMode(true)'))
        self.assertLess(body.index('FullScreenAfterToggle(widget->IsFullscreen())'), body.index('ToggleBrowserFullscreenMode(true)'))
        self.assertIn('return std::move(done).Run(true, base::Value(full_screen));', body)

    def test_the_host_advertises_both(self):
        host = (LINUX / 'ac_linux_host.cc').read_text()
        self.assertIn('for (const char* capability : yukon::desktop_commands::kWindowCommandCapabilities) capabilities.Append(capability);', host)
        core = (DESKTOP / 'ac_desktop_window_commands.h').read_text()
        self.assertIn('kToggleFullScreenCall[] = "YukonShell.toggleFullScreen"', core)
        self.assertIn('kEditCapability[] = "tab.edit"', core)
        self.assertIn('kReadTextCall[] = "YukonShell.readText"', core)
        self.assertIn('kWindowCommandCapabilities[] = {"YukonShell.toggleFullScreen", "tab.edit",\n'
                      '                                                             "YukonShell.readText"}', core)
        self.assertIn('"ac_desktop_window_commands.h"', (DESKTOP / 'BUILD.gn').read_text())

    def test_read_text_answers_the_copy_paste_clipboard_as_plain_text_and_takes_no_arguments(self):
        host = (LINUX / 'ac_linux_host.cc').read_text()
        body = host[host.index('if (method == yukon::desktop_commands::kReadTextCall) {'):]
        body = body[:body.index('if (method == "YukonShell.copyText") {')]
        self.assertLess(body.index('takes no arguments'), body.index('ReadText('))
        self.assertIn('clipboard->ReadText(ui::ClipboardBuffer::kCopyPaste,', body)
        self.assertIn('base::Value(base::UTF16ToUTF8(text))', body)
        self.assertIn('if (!clipboard) return std::move(done).Run(true, base::Value(""));', body)


if __name__ == '__main__':
    unittest.main()
