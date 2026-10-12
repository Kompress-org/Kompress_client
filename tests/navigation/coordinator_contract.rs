//! The runtime view is also the router identity; there is no routing identifier.
use client::buffer::AppView;
use client::navigation::{Page, Router};

#[test]
fn form_routes_preserve_the_selected_path() {
    let mut router = Router::new();
    for path in ["books/invoices", "books/customers", "other/invoices"] {
        let view = AppView::Form(path.into());
        router.load(&view);
        assert!(router.matches_view(&view));
        assert!(matches!(&router.current, Page::Form(actual) if actual == path));
    }
}

#[test]
fn page_parameters_remain_part_of_the_workspace_identity() {
    let mut router = Router::new();
    for profile_name in ["first", "second"] {
        let view = AppView::AddValidationSet {
            profile_name: profile_name.into(),
        };
        router.load(&view);
        assert!(router.matches_view(&view));
    }
}
