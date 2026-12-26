import unittest
from support import LINUX, DESKTOP, inline_body as body


class SharedDesktopOpsWiringTests(unittest.TestCase):
    def setUp(self):
        self.host = (LINUX / 'ac_linux_app_host.cc').read_text()
        self.observer = (DESKTOP / 'ac_desktop_tab_observer.cc').read_text()

    def test_linux_app_host_dispatches_shared_window_and_engine_ops(self):
        window_op = body(self.host, 'void DispatchWindowOp(')
        self.assertIn('yukon::desktop::DispatchDesktopWindowOp(', window_op)
        self.assertLess(
            window_op.index('yukon::desktop::DispatchDesktopWindowOp('),
            window_op.index('reply.SendError("unsupported")'),
        )
        engine_op = body(self.host, 'void DispatchEngineOp(')
        self.assertIn('yukon::desktop::DispatchDesktopEngineOp(', engine_op)
        self.assertLess(
            engine_op.index('yukon::desktop::DispatchDesktopEngineOp('),
            engine_op.index('reply.SendError("unsupported")'),
        )
        self.assertIn('DispatchDesktopEngineOp(op, args, EngineOpHooks())', engine_op)
        engine_hooks = body(self.host, 'yukon::desktop::DesktopEngineOpHooks EngineOpHooks(')
        self.assertIn('g_yukon_pip_close_pauses_video = pauses;', engine_hooks)
        window_hooks = body(self.host, 'yukon::desktop::DesktopWindowOpHooks WindowOpHooks(')
        for expected in (
            'hooks.core = &core_;',
            '&LinuxAppHost::ExistingBrowserIn',
            '&LinuxAppHost::NewPage',
            '&LinuxAppHost::CloseNewPage',
            '&LinuxAppHost::AttachTab',
            'extension_views_.contains(key)',
        ):
            self.assertIn(expected, window_hooks)

    def test_linux_app_host_manages_extension_install_prompt_lifecycle(self):
        start = body(self.host, 'bool StartLibrary(')
        self.assertIn('yukon::desktop::InstallDesktopExtensionInstallPrompt(', start)
        self.assertIn('host->Emit("bridge", std::move(event));', start)
        self.assertIn('yukon::desktop::UninstallDesktopExtensionInstallPrompt();', start)
        stop = body(self.host, 'void StopLibrary(')
        self.assertIn('yukon::desktop::UninstallDesktopExtensionInstallPrompt();', stop)
        fail = body(self.host, 'void FailStart(')
        self.assertIn('yukon::desktop::UninstallDesktopExtensionInstallPrompt();', fail)

    def test_desktop_tab_observer_tracks_autofill_focus_on_attach(self):
        attach_start = self.observer.index('DesktopTabObserver* DesktopTabObserver::Attach(')
        attach = self.observer[attach_start:self.observer.index('\n}\n', attach_start)]
        self.assertIn('TrackDesktopAutofillFocus(contents);', attach)


if __name__ == '__main__':
    unittest.main()
