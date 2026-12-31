#![cfg(target_os = "ios")]

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{ClassType, MainThreadMarker, MainThreadOnly, Message, define_class, sel};
use objc2_foundation::{NSIndexPath, NSInteger, NSString, ns_string};
use objc2_ui_kit::*;

use kit_core::{Kind, Op};

type Host = Box<dyn Fn(Op)>;

thread_local! {
    static START: OnceCell<Box<dyn Fn(Host)>> = const { OnceCell::new() };
    static COUNTS: RefCell<HashMap<NSInteger, usize>> = RefCell::default();
}

pub fn run<V: kit_core::View + 'static>(app: fn() -> V) {
    START.with(|s| s.set(Box::new(move |host| kit_core::start(host, app))).ok());
    Scene::class();
    UIApplication::main(None, None, MainThreadMarker::new().unwrap());
}

define_class!(
    #[unsafe(super(UIResponder))]
    #[thread_kind = MainThreadOnly]
    #[name = "KitScene"]
    struct Scene;

    unsafe impl NSObjectProtocol for Scene {}
    unsafe impl UIWindowSceneDelegate for Scene {}

    unsafe impl UISceneDelegate for Scene {
        #[unsafe(method(scene:willConnectToSession:options:))]
        fn connect(&self, scene: &UIScene, _: &UISceneSession, _: &UISceneConnectionOptions) {
            let mtm = self.mtm();
            let page = UIViewController::new(mtm);
            let window =
                UIWindow::initWithWindowScene(UIWindow::alloc(mtm), scene.downcast_ref().unwrap());
            window.setRootViewController(Some(&UINavigationController::initWithRootViewController(
                UINavigationController::alloc(mtm),
                &page,
            )));
            START.with(|start| start.get().unwrap()(self.host(page)));
            window.makeKeyAndVisible();
            std::mem::forget(window);
        }
    }

    impl Scene {
        #[unsafe(method(tap:))]
        fn tap(&self, button: &UIButton) {
            kit_core::tap(button.tag() as usize);
        }
    }

    unsafe impl UITableViewDataSource for Scene {
        #[unsafe(method(tableView:numberOfRowsInSection:))]
        fn count(&self, table: &UITableView, _: NSInteger) -> NSInteger {
            COUNTS.with_borrow(|c| c.get(&table.tag()).map_or(0, |n| *n as NSInteger))
        }

        #[unsafe(method_id(tableView:cellForRowAtIndexPath:))]
        fn cell(&self, table: &UITableView, path: &NSIndexPath) -> Retained<UITableViewCell> {
            let cell =
                table.dequeueReusableCellWithIdentifier_forIndexPath(ns_string!("row"), path);
            let content = cell.defaultContentConfiguration();
            let text = kit_core::row(table.tag() as usize, path.row() as usize);
            content.setText(Some(&NSString::from_str(&text)));
            cell.setContentConfiguration(Some(ProtocolObject::from_ref(&*content)));
            cell
        }
    }
);

impl Scene {
    fn host(&self, page: Retained<UIViewController>) -> Host {
        let stack = UIStackView::new(self.mtm());
        stack.setAxis(UILayoutConstraintAxis::Vertical);
        stack.setSpacing(8.0);
        stack.setLayoutMarginsRelativeArrangement(true);
        stack.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
        page.setView(Some(&stack));

        let scene = self.retain();
        let views = RefCell::new(Vec::<Retained<UIView>>::new());
        Box::new(move |op| match op {
            Op::Add(id, kind) => {
                let view = scene.view(kind);
                view.setTag(id as NSInteger);
                stack.addArrangedSubview(&view);
                views.borrow_mut().push(view);
            }
            Op::Text(id, text) => {
                let (view, text) = (&views.borrow()[id], NSString::from_str(&text));
                if let Some(label) = view.downcast_ref::<UILabel>() {
                    label.setText(Some(&text));
                } else if let Some(button) = view.downcast_ref::<UIButton>() {
                    button.setTitle_forState(Some(&text), UIControlState::Normal);
                } else {
                    page.setTitle(Some(&text));
                }
            }
            Op::Count(id, count) => {
                COUNTS.with_borrow_mut(|c| c.insert(id as NSInteger, count));
                views.borrow()[id]
                    .downcast_ref::<UITableView>()
                    .unwrap()
                    .reloadData();
            }
        })
    }

    fn view(&self, kind: Kind) -> Retained<UIView> {
        let mtm = self.mtm();
        match kind {
            Kind::Title => {
                let view = UIView::new(mtm);
                view.setHidden(true);
                view
            }
            Kind::Text => UILabel::new(mtm).into_super(),
            Kind::Button => {
                let button = UIButton::new(mtm);
                button
                    .setConfiguration(Some(&UIButtonConfiguration::filledButtonConfiguration(mtm)));
                unsafe {
                    button.addTarget_action_forControlEvents(
                        Some(self),
                        sel!(tap:),
                        UIControlEvents::TouchUpInside,
                    )
                };
                button.into_super().into_super()
            }
            Kind::List => {
                let table = UITableView::new(mtm);
                unsafe {
                    table.registerClass_forCellReuseIdentifier(
                        Some(UITableViewCell::class()),
                        ns_string!("row"),
                    )
                };
                table.setDataSource(Some(ProtocolObject::from_ref(self)));
                table.into_super().into_super()
            }
        }
    }
}
