use super::{model, state::*};
use common::proto::kompress::posting_templates::{
    self as api, PostingSide, PostingTemplateInputKind as Kind,
};
use tui_pages::canvas::DataProvider;

fn page(kind: Kind, required: bool) -> PageState {
    PageState::new(
        api::PostingTemplateDescription {
            name: "Test".into(),
            currency: "EUR".into(),
            inputs: vec![api::PostingTemplateInput {
                key: "value".into(),
                label: "Value".into(),
                kind: kind as i32,
                required,
                ..Default::default()
            }],
            ..Default::default()
        }
        .try_into()
        .unwrap(),
        Some("Europe/Bratislava"),
    )
}
fn key() -> Key {
    ("company".into(), 42)
}
fn fill(page: &mut PageState, document: &str, value: &str) {
    page.editor
        .data_provider_mut()
        .set_field_value(0, document.into());
    page.editor
        .data_provider_mut()
        .set_field_value(1, "2026-11-01".into());
    page.editor
        .data_provider_mut()
        .set_field_value(2, value.into());
}
fn raw_preview() -> api::PostingTemplatePreview {
    let money = || {
        Some(common::proto::kompress::common::Money {
            amount: "10.5".into(),
            currency: "EUR".into(),
        })
    };
    api::PostingTemplatePreview {
        currency: "EUR".into(),
        total_debit: money(),
        total_credit: money(),
        rows: vec![api::GeneratedPostingRow {
            side: PostingSide::Debit as i32,
            amount: money(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn request_trims_and_drops_empty_inputs() {
    let mut page = page(Kind::Text, false);
    fill(&mut page, "  DOC  ", "  value  ");
    let request = page.request(&key());
    assert_eq!(request.document, "DOC");
    assert_eq!(request.inputs["value"], "value");
    fill(&mut page, "DOC", "  ");
    assert!(page.request(&key()).inputs.is_empty());
}
#[test]
fn kind_and_side_reject_unspecified_and_unknown() {
    for value in [0, -1, 99] {
        assert!(model::input_kind(value).is_err());
        assert!(model::side(value).is_err());
    }
    assert_eq!(
        model::input_kind(Kind::Account as i32).unwrap(),
        Kind::Account
    );
    assert_eq!(
        model::side(PostingSide::Credit as i32).unwrap(),
        PostingSide::Credit
    );
}
#[test]
fn active_filter_matches_generic_table_values() {
    for value in [
        serde_json::json!(true),
        serde_json::json!("true"),
        serde_json::json!("t"),
    ] {
        assert!(model::active(&value));
    }
    for value in [
        serde_json::json!(false),
        serde_json::json!("false"),
        serde_json::json!(1),
        serde_json::Value::Null,
    ] {
        assert!(!model::active(&value));
    }
}
#[test]
fn preview_becomes_stale_after_request_changes() {
    let mut page = page(Kind::Text, false);
    fill(&mut page, "DOC", "x");
    let request = page.request(&key());
    assert!(!page.fresh(&request));
    page.preview = Some((request.clone(), model::preview(raw_preview()).unwrap()));
    assert!(page.fresh(&request));
    fill(&mut page, "DOC2", "x");
    assert!(!page.fresh(&page.request(&key())));
}
#[test]
fn idempotency_reuses_key_and_timestamp_until_request_changes() {
    let mut page = page(Kind::Text, false);
    fill(&mut page, "DOC", "x");
    let request = page.request(&key());
    let first = page.operation(&request);
    assert_eq!(first, page.operation(&request));
    let mut changed = request.clone();
    changed.inputs.insert("value".into(), "y".into());
    let next = page.operation(&changed);
    assert_ne!(first.idempotency_key, next.idempotency_key);
    assert_eq!(next, page.operation(&changed));
    page.reset(true);
    assert!(page.pending.is_none());
    assert!(page.preview.is_none());
    assert_eq!(page.editor.data_provider().field_value(1), "2026-11-01");
}
#[test]
fn money_mismatch_in_rows_and_totals_is_rejected() {
    let good = model::preview(raw_preview()).unwrap();
    assert_eq!(good.debit, "10.50");
    for index in 0..3 {
        let mut raw = raw_preview();
        match index {
            0 => raw.rows[0].amount.as_mut().unwrap().currency = "USD".into(),
            1 => raw.total_debit.as_mut().unwrap().currency = "USD".into(),
            _ => raw.total_credit.as_mut().unwrap().currency = "USD".into(),
        }
        assert!(model::preview(raw).is_err());
    }
    let mut raw = raw_preview();
    raw.rows[0].side = 0;
    assert!(model::preview(raw).is_err());
}
#[test]
fn local_validation_checks_document_dates_required_and_record_ids() {
    let mut page = page(Kind::Record, true);
    fill(&mut page, "DOC", "1");
    let mut request = page.request(&key());
    assert!(model::validate(&request, &page.description).is_ok());
    for invalid in ["", "0", "-1", "x", "9223372036854775808"] {
        request.inputs.insert("value".into(), invalid.into());
        assert!(model::validate(&request, &page.description).is_err());
    }
    request = page.request(&key());
    request.document.clear();
    assert!(model::validate(&request, &page.description).is_err());
    request.document = "DOC".into();
    request.date = "2026-02-30".into();
    assert!(model::validate(&request, &page.description).is_err());
    let mut dates = self::page(Kind::Date, true);
    fill(&mut dates, "DOC", "2026-02-30");
    assert!(model::validate(&dates.request(&key()), &dates.description).is_err());
    fill(&mut dates, "DOC", "2026-02-28");
    assert!(model::validate(&dates.request(&key()), &dates.description).is_ok());
    let mut money = self::page(Kind::Money, false);
    fill(&mut money, "DOC", "server validates this");
    assert!(model::validate(&money.request(&key()), &money.description).is_ok());
}

#[test]
fn revert_clears_draft_preview_and_operation_and_restores_defaults() {
    let mut page = page(Kind::Text, false);
    let default_date = page.default_date.clone();
    fill(&mut page, "DOC", "x");
    assert!(page.dirty());
    let request = page.request(&key());
    page.operation(&request);
    page.preview = Some((request, model::preview(raw_preview()).unwrap()));
    page.reset(false);
    assert!(!page.dirty());
    assert!(page.pending.is_none());
    assert!(page.preview.is_none());
    let request = page.request(&key());
    assert!(request.document.is_empty());
    assert!(request.inputs.is_empty());
    assert_eq!(request.date, default_date);
}

#[test]
fn drafts_are_isolated_by_profile_and_template() {
    let mut runtime = Runtime::default();
    for key in [("a".into(), 1), ("a".into(), 2), ("b".into(), 1)] {
        let mut page = page(Kind::Text, false);
        fill(&mut page, &format!("{}-{}", key.0, key.1), "draft");
        runtime.pages.insert(key, page);
    }
    assert_eq!(
        runtime.pages[&("a".into(), 1)]
            .request(&("a".into(), 1))
            .document,
        "a-1"
    );
    assert_eq!(
        runtime.pages[&("a".into(), 2)]
            .request(&("a".into(), 2))
            .document,
        "a-2"
    );
    assert_eq!(
        runtime.pages[&("b".into(), 1)]
            .request(&("b".into(), 1))
            .document,
        "b-1"
    );
}

#[test]
fn list_selection_maps_rows_to_template_ids() {
    let list = super::state::ListState::new(vec![(42, "First".into()), (17, "Second".into())]);
    assert_eq!(list.template_id(0), Some(42));
    assert_eq!(list.template_id(1), Some(17));
    assert_eq!(list.template_id(2), None);
}

#[test]
fn empty_list_selects_nothing() {
    let list = super::state::ListState::default();
    assert_eq!(list.template_id(0), None);
}

#[test]
fn list_requires_a_nonblank_profile() {
    use super::state::selected_profile;
    assert_eq!(selected_profile(None), None);
    assert_eq!(selected_profile(Some("")), None);
    assert_eq!(selected_profile(Some(" \t")), None);
    assert_eq!(selected_profile(Some("profile")), Some("profile"));
}
