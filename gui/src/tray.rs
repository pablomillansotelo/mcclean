//! Native macOS Menu Bar (NSStatusBar) monitor item for McClean.
//! Shows compact live RAM/SSD/CPU metrics and quick Open/Quit actions.

#[cfg(target_os = "macos")]
mod mac {
    use cocoa::appkit::{NSApplication, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem};
    use cocoa::base::{id, nil, NO, YES};
    use cocoa::foundation::{NSAutoreleasePool, NSString};
    use objc::declare::ClassDecl;
    use objc::runtime::{Class, Object, Sel};
    use objc::{msg_send, sel, sel_impl};
    use std::sync::Once;

    static REGISTER_HANDLER: Once = Once::new();

    fn handler_class() -> &'static Class {
        REGISTER_HANDLER.call_once(|| {
            let superclass = Class::get("NSObject").unwrap();
            let mut decl = ClassDecl::new("McCleanStatusHandler", superclass).unwrap();

            extern "C" fn open_app(_this: &Object, _cmd: Sel, _sender: id) {
                unsafe {
                    let app: id = msg_send![Class::get("NSApplication").unwrap(), sharedApplication];
                    app.activateIgnoringOtherApps_(YES);
                    let windows: id = msg_send![app, windows];
                    let count: usize = msg_send![windows, count];
                    if count > 0 {
                        let win: id = msg_send![windows, objectAtIndex: 0usize];
                        let _: () = msg_send![win, makeKeyAndOrderFront: nil];
                    }
                }
            }

            extern "C" fn quit_app(_this: &Object, _cmd: Sel, _sender: id) {
                unsafe {
                    let app: id = msg_send![Class::get("NSApplication").unwrap(), sharedApplication];
                    let _: () = msg_send![app, terminate: nil];
                }
            }

            unsafe {
                decl.add_method(
                    sel!(openMcClean:),
                    open_app as extern "C" fn(&Object, Sel, id),
                );
                decl.add_method(
                    sel!(quitMcClean:),
                    quit_app as extern "C" fn(&Object, Sel, id),
                );
            }
            decl.register();
        });
        Class::get("McCleanStatusHandler").unwrap()
    }

    pub struct MenuBarMonitor {
        status_item: id,
        info_item: id,
        handler: id,
        visible: bool,
    }

    impl MenuBarMonitor {
        pub fn new() -> Self {
            unsafe {
                let _pool = NSAutoreleasePool::new(nil);
                let status_bar = NSStatusBar::systemStatusBar(nil);
                let status_item: id = status_bar.statusItemWithLength_(-1.0); // NSVariableStatusItemLength
                let _: id = msg_send![status_item, retain];

                let button: id = status_item.button();
                let title = NSString::alloc(nil).init_str("McC");
                let _: () = msg_send![button, setTitle: title];

                let handler: id = msg_send![handler_class(), new];

                let menu = NSMenu::new(nil).autorelease();

                let info_title = NSString::alloc(nil).init_str("Cargando métricas...");
                let empty_key = NSString::alloc(nil).init_str("");
                let info_item = NSMenuItem::alloc(nil)
                    .initWithTitle_action_keyEquivalent_(info_title, Sel::from_ptr(std::ptr::null()), empty_key)
                    .autorelease();
                let _: () = msg_send![info_item, setEnabled: NO];
                let _: id = msg_send![info_item, retain];
                menu.addItem_(info_item);

                menu.addItem_(NSMenuItem::separatorItem(nil));

                let open_title = NSString::alloc(nil).init_str("Abrir McClean");
                let open_item = NSMenuItem::alloc(nil)
                    .initWithTitle_action_keyEquivalent_(open_title, sel!(openMcClean:), empty_key)
                    .autorelease();
                let _: () = msg_send![open_item, setTarget: handler];
                menu.addItem_(open_item);

                let quit_title = NSString::alloc(nil).init_str("Salir de McClean");
                let quit_item = NSMenuItem::alloc(nil)
                    .initWithTitle_action_keyEquivalent_(quit_title, sel!(quitMcClean:), empty_key)
                    .autorelease();
                let _: () = msg_send![quit_item, setTarget: handler];
                menu.addItem_(quit_item);

                status_item.setMenu_(menu);

                Self {
                    status_item,
                    info_item,
                    handler,
                    visible: true,
                }
            }
        }

        pub fn update(&self, cpu_pct: f32, mem_pct: f32, free_gb: f64, disk_pct: f32) {
            if !self.visible {
                return;
            }
            unsafe {
                let _pool = NSAutoreleasePool::new(nil);
                let button: id = self.status_item.button();
                let short = format!("McC {:.0}% · {:.0}G", mem_pct, free_gb);
                let short_ns = NSString::alloc(nil).init_str(&short);
                let _: () = msg_send![button, setTitle: short_ns];

                let detail = format!(
                    "CPU {:.0}%  ·  RAM {:.0}%  ·  SSD {:.0}% ({:.1} GB libres)",
                    cpu_pct, mem_pct, disk_pct, free_gb
                );
                let detail_ns = NSString::alloc(nil).init_str(&detail);
                let _: () = msg_send![self.info_item, setTitle: detail_ns];
            }
        }

        pub fn set_visible(&mut self, visible: bool) {
            self.visible = visible;
            unsafe {
                let _: () = msg_send![self.status_item, setVisible: if visible { YES } else { NO }];
            }
        }

        pub fn is_visible(&self) -> bool {
            self.visible
        }
    }

    impl Drop for MenuBarMonitor {
        fn drop(&mut self) {
            unsafe {
                let status_bar = NSStatusBar::systemStatusBar(nil);
                let _: () = msg_send![status_bar, removeStatusItem: self.status_item];
                let _: () = msg_send![self.status_item, release];
                let _: () = msg_send![self.info_item, release];
                let _: () = msg_send![self.handler, release];
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub use mac::MenuBarMonitor;

#[cfg(not(target_os = "macos"))]
pub struct MenuBarMonitor;

#[cfg(not(target_os = "macos"))]
impl MenuBarMonitor {
    pub fn new() -> Self {
        Self
    }
    pub fn update(&self, _cpu_pct: f32, _mem_pct: f32, _free_gb: f64, _disk_pct: f32) {}
    pub fn set_visible(&mut self, _visible: bool) {}
    pub fn is_visible(&self) -> bool {
        false
    }
}
