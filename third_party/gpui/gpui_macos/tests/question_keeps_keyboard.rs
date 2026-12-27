#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use gpui::{
        Bounds, EmptyView, Platform, TitlebarOptions, WindowHandle, WindowId, WindowKind,
        WindowParams, point, px, size,
    };
    use gpui_macos::MacPlatform;
    use objc2::{
        DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
    };
    use objc2_app_kit::{NSApplication, NSBackingStoreType, NSWindow, NSWindowStyleMask};
    use objc2_foundation::{NSDate, NSPoint, NSRect, NSRunLoop, NSSize};
    use std::cell::Cell;

    define_class!(
        #[unsafe(super(NSWindow))]
        #[thread_kind = MainThreadOnly]
        #[ivars = Cell<usize>]
        struct Question;

        impl Question {
            #[unsafe(method(makeKeyAndOrderFront:))]
            fn make_key_and_order_front(&self, sender: Option<&objc2::runtime::AnyObject>) {
                self.ivars().set(self.ivars().get() + 1);
                let _: () = unsafe { msg_send![super(self), makeKeyAndOrderFront: sender] };
            }
        }
    );

    let main_thread = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(main_thread);
    let platform = MacPlatform::new(false);
    let window = platform
        .open_window(
            WindowHandle::<EmptyView>::new(WindowId::from(1u64)).into(),
            WindowParams {
                bounds: Bounds::new(point(px(80.), px(80.)), size(px(640.), px(480.))),
                titlebar: Some(TitlebarOptions {
                    appears_transparent: true,
                    ..Default::default()
                }),
                kind: WindowKind::Normal,
                is_movable: true,
                app_owns_titlebar_drag: false,
                restore_position: false,
                is_resizable: true,
                is_minimizable: true,
                focus: false,
                show: false,
                icon: None,
                display_id: None,
                app_id: None,
                window_min_size: None,
                tabbing_identifier: None,
                use_display_p3: false,
                deep_color: false,
                host_window: None,
            },
        )
        .unwrap();
    let question: Retained<Question> = unsafe {
        msg_send![
            super(Question::alloc(main_thread).set_ivars(Cell::new(0))),
            initWithContentRect: NSRect::new(NSPoint::new(0., 0.), NSSize::new(260., 218.)),
            styleMask: NSWindowStyleMask::Titled,
            backing: NSBackingStoreType::Buffered,
            defer: false
        ]
    };
    unsafe { question.setReleasedWhenClosed(false) };
    let given_keyboard_by_activating = || {
        let before = question.ivars().get();
        window.activate();
        NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.3));
        question.ivars().get() - before
    };
    assert_eq!(given_keyboard_by_activating(), 0, "nothing asks");
    let session = app.beginModalSessionForWindow(&question);
    assert!(app.modalWindow().is_some(), "the question blocks the app");
    for _ in 0..2 {
        assert_eq!(
            given_keyboard_by_activating(),
            1,
            "the question keeps the keyboard"
        );
    }
    unsafe { app.endModalSession(session) };
    question.orderOut(None);
    assert_eq!(
        given_keyboard_by_activating(),
        0,
        "the question is answered"
    );
    println!("a question that blocks the app keeps the keyboard");
}
