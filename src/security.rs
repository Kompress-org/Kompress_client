use crate::focus_manager::FORM_EDITOR;
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::{
    buffer::AppView,
    executor::{
        action::AppAction,
        handler::{ActionHandler, PageOutcome},
    },
    focus_manager::{ClientFocusManager, ClientPageSpec, FocusQuery, FocusTarget},
    navigation::{Page, Router},
    services::grpc_client::GrpcClient,
    state::app::state::AppState,
};
use anyhow::{Result, ensure};
use common::proto::kompress::auth::{LoginResponse, TotpSetup, TwoFactorStatus};
use kompress_app::two_factor;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    widgets::{Block, Borders, Paragraph, Wrap},
};
use tokio::task::JoinHandle;
use tui_pages::{
    canvas::{DataProvider, FormEditor, render_canvas, render_canvas_without_cursor},
    define_buttons,
};

fn parse_rule(value: &str) -> Result<Option<common::proto::kompress::auth::AuthenticationPolicy>> {
    use common::proto::kompress::auth::{
        AuthenticationGroup, AuthenticationMethod as M, AuthenticationPolicy,
    };
    if value.trim().is_empty() {
        return Ok(None);
    }
    let groups = value
        .split('|')
        .map(|part| {
            let methods = part
                .split('+')
                .map(|method| {
                    Ok(match method.trim() {
                        "password" => M::Password,
                        "ssh" => M::Ssh,
                        "totp" => M::Totp,
                        _ => anyhow::bail!(
                            "Use password, ssh, totp, + for all, and | for alternatives"
                        ),
                    } as i32)
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(AuthenticationGroup { methods })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(AuthenticationPolicy { groups }))
}
/// Seconds in a whole number of minutes, hours or 24-hour days, the units the
/// policy duration fields are edited in.
fn policy_seconds(value: &str, unit: jiff::Unit) -> Result<u32> {
    let count = i64::from(value.trim().parse::<u32>()?);
    let span = match unit {
        jiff::Unit::Minute => jiff::Span::new().try_minutes(count)?,
        jiff::Unit::Hour => jiff::Span::new().try_hours(count)?,
        jiff::Unit::Day => jiff::Span::new().try_days(count)?,
        unit => anyhow::bail!("Policy durations are not edited in {unit:?}"),
    };
    let seconds = span
        .to_duration(jiff::SpanRelativeTo::days_are_24_hours())?
        .as_secs();
    u32::try_from(seconds).map_err(|_| anyhow::anyhow!("Duration is too large"))
}

/// A policy duration in whole minutes, hours or 24-hour days, truncated.
fn whole_units(seconds: u32, unit: jiff::Unit) -> String {
    jiff::Span::new()
        .try_seconds(seconds)
        .and_then(|span| {
            span.round(
                jiff::SpanRound::new()
                    .largest(unit)
                    .smallest(unit)
                    .mode(jiff::RoundMode::Trunc)
                    .days_are_24_hours(),
            )
        })
        .map(|span| match unit {
            jiff::Unit::Minute => span.get_minutes().to_string(),
            jiff::Unit::Hour => span.get_hours().to_string(),
            jiff::Unit::Day => span.get_days().to_string(),
            _ => String::new(),
        })
        .unwrap_or_default()
}

fn show_rule(rule: Option<&common::proto::kompress::auth::AuthenticationPolicy>) -> String {
    use common::proto::kompress::auth::AuthenticationMethod as M;
    rule.map(|rule| {
        rule.groups
            .iter()
            .map(|group| {
                group
                    .methods
                    .iter()
                    .map(|method| match M::try_from(*method) {
                        Ok(M::Password) => "password",
                        Ok(M::Ssh) => "ssh",
                        Ok(M::Totp) => "totp",
                        _ => "invalid",
                    })
                    .collect::<Vec<_>>()
                    .join("+")
            })
            .collect::<Vec<_>>()
            .join("|")
    })
    .unwrap_or_default()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Verify,
    Settings,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Load,
    Begin,
    Confirm,
    CancelSetup,
    Disable,
    Regenerate,
    RecoverCodes,
    Verify,
    SaveCodes,
    SaveSettings,
    RevokeOtherSessions,
    VerifyAction,
}
define_buttons!(SecurityButton {
    Load,
    Begin,
    Confirm,
    CancelSetup,
    Disable,
    Regenerate,
    RecoverCodes,
    Verify,
    SaveCodes,
    DismissCodes,
    SaveSettings,
    RevokeOtherSessions,
    VerifyAction,
    SshKeys,
    Password,
    Return
});

#[derive(Clone)]
pub struct Fields {
    mode: Mode,
    password: String,
    password_display: String,
    code: String,
    recovery: String,
    export_path: String,
    idle_minutes: String,
    session_hours: String,
    unused_days: String,
    allow_persistent: String,
    login_rule: String,
    sensitive_rule: String,
    scope: String,
    can_edit: bool,
}
impl Fields {
    fn new(mode: Mode) -> Self {
        Self {
            mode,
            password: String::new(),
            password_display: String::new(),
            code: String::new(),
            recovery: String::new(),
            export_path: String::new(),
            idle_minutes: String::new(),
            session_hours: String::new(),
            unused_days: "30".into(),
            allow_persistent: "yes".into(),
            login_rule: String::new(),
            sensitive_rule: String::new(),
            scope: "user".into(),
            can_edit: false,
        }
    }
    fn clear_secrets(&mut self) {
        self.password.clear();
        self.password_display.clear();
        self.code.clear();
        self.recovery.clear();
    }
    fn proof(&self) -> Result<common::proto::kompress::auth::SecondFactorProof> {
        ensure!(
            self.code.trim().is_empty() || self.recovery.trim().is_empty(),
            "Enter an authenticator code or a recovery code, not both"
        );
        ensure!(
            !self.code.trim().is_empty() || !self.recovery.trim().is_empty(),
            "Enter a verification code"
        );
        Ok(if self.recovery.trim().is_empty() {
            two_factor::proof(self.code.clone(), false)
        } else {
            two_factor::proof(self.recovery.clone(), true)
        })
    }
    fn slot(&self, index: usize) -> usize {
        if self.mode == Mode::Verify {
            index + 1
        } else {
            index
        }
    }
}
impl DataProvider for Fields {
    fn field_count(&self) -> usize {
        if self.mode == Mode::Verify { 2 } else { 11 }
    }
    fn field_name(&self, index: usize) -> &str {
        match self.slot(index) {
            0 => "Current password",
            1 => "Authenticator code",
            2 => "Recovery code (alternative)",
            3 => "Save recovery codes to file",
            4 => "Idle lock (minutes; blank = off)",
            5 => "Require sign-in (hours; blank = off)",
            6 => "Expire unused access (days)",
            7 => "Allow keep signed in (yes/no)",
            8 => "Everyday rule (blank = inherit; password+totp|ssh+totp)",
            9 => "Sensitive rule (blank = inherit)",
            10 => "Policy scope (user/server)",
            _ => "",
        }
    }
    fn field_value(&self, index: usize) -> &str {
        match self.slot(index) {
            0 => &self.password,
            1 => &self.code,
            2 => &self.recovery,
            3 => &self.export_path,
            4 => &self.idle_minutes,
            5 => &self.session_hours,
            6 => &self.unused_days,
            7 => &self.allow_persistent,
            8 => &self.login_rule,
            9 => &self.sensitive_rule,
            10 => &self.scope,
            _ => "",
        }
    }
    fn set_field_value(&mut self, index: usize, value: String) {
        match self.slot(index) {
            0 => {
                self.password_display = "•".repeat(value.chars().count());
                self.password = value;
            }
            1 => self.code = value,
            2 => self.recovery = value,
            3 => self.export_path = value,
            4 => self.idle_minutes = value,
            5 => self.session_hours = value,
            6 => self.unused_days = value,
            7 => self.allow_persistent = value,
            8 => self.login_rule = value,
            9 => self.sensitive_rule = value,
            10 => self.scope = value,
            _ => {}
        }
    }
    fn display_value(&self, index: usize) -> Option<&str> {
        (self.slot(index) == 0).then_some(self.password_display.as_str())
    }
}
enum Outcome {
    Status(TwoFactorStatus),
    Setup(TotpSetup),
    Codes(Vec<String>),
    Login(LoginResponse),
    Saved,
    Settings(
        common::proto::kompress::auth::SecuritySettings,
        TwoFactorStatus,
    ),
    Loaded(
        TwoFactorStatus,
        common::proto::kompress::auth::SecuritySettings,
    ),
    ActionVerified(TwoFactorStatus),
    SetupCancelled,
    OtherSessionsRevoked,
}
pub struct SecurityPage {
    pub editor: FormEditor<Fields>,
    mode: Mode,
    status: Option<TwoFactorStatus>,
    setup: Option<TotpSetup>,
    codes: Vec<String>,
    message: String,
    pending: Option<JoinHandle<Result<Outcome>>>,
}
impl std::fmt::Debug for SecurityPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecurityPage")
            .field("mode", &self.mode)
            .finish_non_exhaustive()
    }
}
impl Drop for SecurityPage {
    fn drop(&mut self) {
        if let Some(task) = &self.pending {
            task.abort();
        }
        if self.mode == Mode::Verify {
            crate::connection_management::abandon_verification();
        }
    }
}
impl SecurityPage {
    pub fn new(mode: Mode) -> Self {
        let mut page = Self {
            editor: FormEditor::new(Fields::new(mode)),
            mode,
            status: None,
            setup: None,
            codes: Vec::new(),
            message: String::new(),
            pending: None,
        };
        if mode == Mode::Settings {
            page.start(Operation::Load);
        }
        page
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn app_view(&self) -> AppView {
        if self.mode == Mode::Verify {
            AppView::VerifyLogin
        } else {
            AppView::Security
        }
    }
    fn buttons(&self) -> Vec<(SecurityButton, &'static str)> {
        if self.mode == Mode::Verify {
            return vec![
                (SecurityButton::Verify, "Verify sign-in"),
                (SecurityButton::Return, "Cancel"),
            ];
        }
        if !self.codes.is_empty() {
            return vec![
                (SecurityButton::SaveCodes, "Save codes"),
                (SecurityButton::DismissCodes, "Codes saved"),
            ];
        }
        let mut buttons = if self.setup.is_some() {
            vec![
                (SecurityButton::Confirm, "Confirm setup"),
                (SecurityButton::Begin, "Restart setup"),
                (SecurityButton::CancelSetup, "Cancel setup"),
            ]
        } else if self.status.as_ref().is_some_and(|s| s.enabled) {
            vec![
                (SecurityButton::Regenerate, "Replace codes"),
                (SecurityButton::Disable, "Disable authenticator"),
            ]
        } else {
            vec![(SecurityButton::Begin, "Set up authenticator")]
        };
        if self
            .status
            .as_ref()
            .is_some_and(|s| s.can_replace_codes_from_recovery_session)
        {
            buttons.push((SecurityButton::RecoverCodes, "Recover backup codes"));
        }
        buttons.push((SecurityButton::VerifyAction, "Verify password or code"));
        buttons.push((SecurityButton::SaveSettings, "Save security rules"));
        buttons.push((
            SecurityButton::RevokeOtherSessions,
            "Sign out other sessions",
        ));
        buttons.push((SecurityButton::Load, "Refresh status"));
        buttons.push((SecurityButton::SshKeys, "SSH keys and verification"));
        buttons.push((SecurityButton::Password, "Set or change password"));
        buttons.push((SecurityButton::Return, "Return"));
        buttons
    }
    pub fn start(&mut self, operation: Operation) {
        if self.pending.is_some() {
            return;
        }
        let fields = self.editor.data_provider().clone();
        let codes = self.codes.clone();
        let mut visible = fields.clone();
        visible.clear_secrets();
        self.editor = FormEditor::new(visible);
        self.message = "Working…".into();
        self.pending = Some(tokio::spawn(async move {
            if operation == Operation::Verify {
                return Ok(Outcome::Login(
                    crate::connection_management::complete_verification(fields.proof()?).await?,
                ));
            }
            if operation == Operation::SaveCodes {
                ensure!(
                    !codes.is_empty() && !fields.export_path.trim().is_empty(),
                    "Enter a file path for the recovery codes"
                );
                use std::io::Write;
                let mut options = std::fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                let mut file = options.open(fields.export_path.trim())?;
                file.write_all(format!("Kompress recovery codes\nEach code can be used once, with your password or SSH key. Keep them somewhere safe.\n\n{}\n", codes.join("\n")).as_bytes())?;
                file.sync_all()?;
                return Ok(Outcome::Saved);
            }
            let session = crate::connection_management::session()?;
            Ok(match operation {
                Operation::Load => Outcome::Loaded(
                    two_factor::status(&session).await?,
                    two_factor::settings(&session).await?,
                ),
                Operation::SaveSettings => {
                    let scope = match fields.scope.trim() {
                        "user" => common::proto::kompress::auth::SecurityPolicyScope::User,
                        "server" if fields.can_edit => {
                            common::proto::kompress::auth::SecurityPolicyScope::Server
                        }
                        _ => anyhow::bail!("Use user scope; only superadmin can use server scope"),
                    };
                    let optional = |value: &str, unit| {
                        if value.trim().is_empty() {
                            Ok(None)
                        } else {
                            policy_seconds(value, unit).map(Some)
                        }
                    };
                    let yes_no = |value: &str| -> Result<bool> {
                        match value.trim().to_lowercase().as_str() {
                            "yes" => Ok(true),
                            "no" => Ok(false),
                            _ => anyhow::bail!("Enter yes or no"),
                        }
                    };
                    let proof = if fields.code.is_empty() && fields.recovery.is_empty() {
                        None
                    } else {
                        Some(fields.proof()?)
                    };
                    Outcome::Settings(
                        two_factor::save_settings(
                            &session,
                            common::proto::kompress::auth::SetSecuritySettingsRequest {
                                policy: Some(common::proto::kompress::auth::SecuritySettings {
                                    allow_persistent_sign_in: yes_no(&fields.allow_persistent)?,
                                    idle_timeout_seconds: optional(&fields.idle_minutes, jiff::Unit::Minute)?,
                                    reauthenticate_after_seconds: optional(
                                        &fields.session_hours,
                                        jiff::Unit::Hour,
                                    )?,
                                    refresh_unused_seconds: policy_seconds(
                                        &fields.unused_days,
                                        jiff::Unit::Day,
                                    )?,
                                    login_policy: parse_rule(&fields.login_rule)?,
                                    sensitive_policy: parse_rule(&fields.sensitive_rule)?,
                                    ..Default::default()
                                }),
                                current_password: fields.password,
                                proof,
                                scope: scope as i32,
                            },
                        )
                        .await?,
                        two_factor::status(&session).await?,
                    )
                }
                Operation::RevokeOtherSessions => {
                    two_factor::revoke_other_sessions(&session).await?;
                    Outcome::OtherSessionsRevoked
                }
                Operation::VerifyAction => {
                    two_factor::verify_action(
                        &session,
                        fields.password.clone(),
                        if fields.code.is_empty() && fields.recovery.is_empty() {
                            None
                        } else {
                            Some(fields.proof()?)
                        },
                    )
                    .await?;
                    Outcome::ActionVerified(two_factor::status(&session).await?)
                }
                Operation::CancelSetup => {
                    two_factor::cancel_setup(&session).await?;
                    Outcome::SetupCancelled
                }
                Operation::RecoverCodes => Outcome::Codes(
                    two_factor::recover_codes(&session, fields.password)
                        .await?
                        .codes,
                ),
                Operation::Begin => {
                    Outcome::Setup(two_factor::begin(&session, fields.password).await?)
                }
                Operation::Confirm => {
                    Outcome::Codes(two_factor::confirm(&session, fields.code).await?.codes)
                }
                Operation::Disable => {
                    let proof = if fields.code.is_empty() && fields.recovery.is_empty() {
                        None
                    } else {
                        Some(fields.proof()?)
                    };
                    Outcome::Status(two_factor::disable(&session, fields.password, proof).await?)
                }
                Operation::Regenerate => {
                    let proof = if fields.code.is_empty() && fields.recovery.is_empty() {
                        None
                    } else {
                        Some(fields.proof()?)
                    };
                    Outcome::Codes(
                        two_factor::regenerate(&session, fields.password, proof)
                            .await?
                            .codes,
                    )
                }
                Operation::Verify | Operation::SaveCodes => unreachable!(),
            })
        }));
    }
}
impl SecurityPage {
    pub fn page_spec(&self) -> crate::focus_manager::ClientPageSpec {
        let mut builder = ClientPageSpec::new().target(FocusTarget::Component(FORM_EDITOR));
        for (button, _) in self.buttons() {
            builder = builder.button(button.into(), ResolvedAction::Activate(button.into()));
        }
        builder
    }
}

impl ActionHandler for SecurityPage {
    fn handle_action(
        &mut self,
        _: &AppState,
        _: &FocusTarget,
        action: &ResolvedAction,
    ) -> Result<PageOutcome> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Save) if self.mode == Mode::Verify => {
                self.handle_button(SecurityButton::Verify.into())
            }
            ResolvedAction::Keybind(KeybindAction::Revert) if self.codes.is_empty() => {
                self.handle_button(SecurityButton::Return.into())
            }
            _ => Ok(PageOutcome::continue_routing()),
        }
    }
    fn handle_button(&mut self, button: crate::focus_manager::PageButton) -> Result<PageOutcome> {
        if self.pending.is_some() {
            return Ok(PageOutcome::none());
        }
        let Some((button, _)) = self
            .buttons()
            .into_iter()
            .find(|(b, _)| crate::focus_manager::PageButton::Security(*b) == button)
        else {
            return Ok(PageOutcome::continue_routing());
        };
        let operation = match button {
            SecurityButton::SshKeys => {
                return Ok(crate::executor::handler::app(
                    AppAction::ReplaceCurrentBuffer(AppView::SshKeys),
                ));
            }
            SecurityButton::Password => {
                return Ok(crate::executor::handler::app(
                    AppAction::ReplaceCurrentBuffer(AppView::ChangePassword),
                ));
            }
            SecurityButton::SaveSettings => Operation::SaveSettings,
            SecurityButton::RevokeOtherSessions => Operation::RevokeOtherSessions,
            SecurityButton::VerifyAction => Operation::VerifyAction,
            SecurityButton::Load => Operation::Load,
            SecurityButton::Begin => Operation::Begin,
            SecurityButton::Confirm => Operation::Confirm,
            SecurityButton::CancelSetup => Operation::CancelSetup,
            SecurityButton::Disable => Operation::Disable,
            SecurityButton::Regenerate => Operation::Regenerate,
            SecurityButton::RecoverCodes => Operation::RecoverCodes,
            SecurityButton::Verify => Operation::Verify,
            SecurityButton::SaveCodes => Operation::SaveCodes,
            SecurityButton::DismissCodes => {
                self.codes.clear();
                self.message = "Recovery codes saved.".into();
                return Ok(PageOutcome::none());
            }
            SecurityButton::Return => {
                return Ok(crate::executor::handler::app(
                    AppAction::ReplaceCurrentBuffer(if self.mode == Mode::Verify {
                        AppView::Login
                    } else {
                        AppView::Auth
                    }),
                ));
            }
        };
        Ok(crate::executor::handler::app(AppAction::Security(
            operation,
        )))
    }
}
impl crate::pages::widgets::PageCanvasWidgets for SecurityPage {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        _: &'a AppState,
        _: Option<&FocusTarget>,
        id: tui_pages::ComponentId,
    ) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == FORM_EDITOR).then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }
    fn canvas_form_editor<'a>(
        &'a mut self,
        _: &'a mut AppState,
        _: Option<&FocusTarget>,
        id: tui_pages::ComponentId,
    ) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        if id != FORM_EDITOR || self.pending.is_some() {
            None
        } else {
            Some(&mut self.editor)
        }
    }
}
pub async fn poll(
    router: &mut Router,
    app: &mut AppState,
    grpc: &mut GrpcClient,
    focus: &mut ClientFocusManager,
) -> bool {
    let Page::Security(page) = &mut router.current else {
        return false;
    };
    if !page.pending.as_ref().is_some_and(|task| task.is_finished()) {
        return false;
    }
    let Some(pending) = page.pending.take() else {
        return false;
    };
    let result = match pending.await {
        Ok(result) => result,
        Err(e) => Err(e.into()),
    };
    match result {
        Ok(Outcome::Loaded(status, settings)) => {
            page.status = Some(status);
            let mut fields = page.editor.data_provider().clone();
            fields.idle_minutes = settings
                .idle_timeout_seconds
                .map(|v| whole_units(v, jiff::Unit::Minute))
                .unwrap_or_default();
            fields.session_hours = settings
                .reauthenticate_after_seconds
                .map(|v| whole_units(v, jiff::Unit::Hour))
                .unwrap_or_default();
            fields.unused_days = whole_units(settings.refresh_unused_seconds, jiff::Unit::Day);
            fields.allow_persistent = if settings.allow_persistent_sign_in {
                "yes"
            } else {
                "no"
            }
            .into();
            fields.login_rule = show_rule(settings.login_policy.as_ref());
            fields.sensitive_rule = show_rule(settings.sensitive_policy.as_ref());
            fields.can_edit = settings.can_edit;
            page.editor = FormEditor::new(fields);
            page.message = format!(
                "Everyday: {}. Sensitive: {}. Minimum everyday: {}. Minimum sensitive: {}. Use + for all methods and | for alternatives. Blank inherits minimums.",
                show_rule(settings.effective_login_policy.as_ref()),
                show_rule(settings.effective_sensitive_policy.as_ref()),
                show_rule(settings.minimum_login_policy.as_ref()),
                show_rule(settings.minimum_sensitive_policy.as_ref())
            );
        }
        Ok(Outcome::Settings(settings, status)) => {
            page.status = Some(status);
            let mut fields = page.editor.data_provider().clone();
            fields.idle_minutes = settings
                .idle_timeout_seconds
                .map(|v| whole_units(v, jiff::Unit::Minute))
                .unwrap_or_default();
            fields.session_hours = settings
                .reauthenticate_after_seconds
                .map(|v| whole_units(v, jiff::Unit::Hour))
                .unwrap_or_default();
            fields.unused_days = whole_units(settings.refresh_unused_seconds, jiff::Unit::Day);
            fields.allow_persistent = if settings.allow_persistent_sign_in {
                "yes"
            } else {
                "no"
            }
            .into();
            fields.login_rule = show_rule(settings.login_policy.as_ref());
            fields.sensitive_rule = show_rule(settings.sensitive_policy.as_ref());
            fields.can_edit = settings.can_edit;
            page.editor = FormEditor::new(fields);
            page.message = "Security rules saved.".into();
        }
        Ok(Outcome::ActionVerified(status)) => {
            page.status = Some(status);
            page.message = "Verified for sensitive account actions for five minutes. Return to your action and retry.".into();
        }
        Ok(Outcome::SetupCancelled) => {
            page.setup = None;
            page.message = "Setup cancelled.".into();
        }
        Ok(Outcome::OtherSessionsRevoked) => {
            page.message = "Your other sessions were signed out.".into()
        }
        Ok(Outcome::Status(status)) => {
            page.status = Some(status);
            page.setup = None;
            page.message = "Security status updated.".into();
        }
        Ok(Outcome::Setup(setup)) => {
            page.setup = Some(setup);
            page.message =
                "Add the setup key to your authenticator, then confirm its code within 10 minutes."
                    .into();
        }
        Ok(Outcome::Codes(codes)) => {
            let view = match crate::connection_management::session().and_then(|session| session.view()) {
                Ok(view) => view,
                Err(error) => {
                    page.message = format!("{error:#}");
                    return true;
                }
            };
            if !view.requires_security_setup {
                match crate::table_scope::load_profile_tree(grpc).await {
                    Ok(tree) => app.profile_tree = tree,
                    Err(error) => {
                        tracing::warn!("Could not load profiles after enrollment: {error}")
                    }
                }
            }
            page.status = Some(TwoFactorStatus {
                enabled: true,
                recovery_codes_remaining: codes.len() as u32,
                setup_available: true,
                can_replace_codes_from_recovery_session: false,
            });
            page.setup = None;
            page.codes = codes;
            page.message = "Save these codes now. They will not be shown again. Other sessions were signed out.".into();
        }
        Ok(Outcome::Saved) => {
            page.message = "Recovery codes saved. Keep the file somewhere safe.".into()
        }
        Ok(Outcome::Login(response)) => {
            grpc.set_auth_token(Some(response.access_token.clone()));
            let result = match crate::table_scope::load_profile_tree(grpc).await {
                Ok(tree) => {
                    app.profile_tree = tree;
                    crate::pages::login::LoginResult::Success(response)
                }
                Err(e) => crate::pages::login::LoginResult::Failure(e.to_string()),
            };
            crate::pages::login::apply_login_result(result, app, focus);
            grpc.set_auth_token(app.auth_state.auth_token.clone());
        }
        Err(e) => page.message = e.to_string(),
    }
    true
}
pub fn render(
    f: &mut Frame,
    area: Rect,
    theme: &crate::config::colors::themes::Theme,
    page: &SecurityPage,
    focus: &FocusQuery,
) -> Option<crate::ui::overlay::CanvasSuggestionsOverlayAnchor> {
    let block = Block::default()
        .title(if page.mode == Mode::Verify {
            "Verify sign-in"
        } else {
            "Account / Security"
        })
        .borders(Borders::ALL)
        .style(theme.app_bg);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let info = if !page.codes.is_empty() {
        page.codes.join("\n")
    } else if let Some(setup) = &page.setup {
        format!(
            "Authenticator setup key: {}\nType: time-based (TOTP), 6 digits, 30 seconds. Compatible with Google Authenticator and other TOTP apps.",
            setup.secret
        )
    } else if let Some(status) = &page.status {
        format!(
            "Authenticator: {}. Recovery codes remaining: {}. {}",
            if status.enabled {
                "enabled"
            } else {
                "disabled"
            },
            status.recovery_codes_remaining,
            if status.can_replace_codes_from_recovery_session {
                "Recent recovery verification: enter your password and choose Recover backup codes within five minutes."
            } else if !status.enabled && !status.setup_available {
                "The server administrator must configure authenticator setup."
            } else {
                ""
            }
        )
    } else {
        "Use an authenticator code or a recovery code to finish signing in.".into()
    };
    let buttons = page.buttons();
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(if page.codes.is_empty() { 4 } else { 11 }),
            Constraint::Min(4),
            Constraint::Length(3),
            Constraint::Length(3 * buttons.len().div_ceil(3) as u16),
        ])
        .split(inner);
    f.render_widget(
        Paragraph::new(info)
            .wrap(Wrap { trim: true })
            .style(theme.text),
        rows[0],
    );
    if focus.is_on_canvas() && page.pending.is_none() {
        render_canvas(f, rows[1], &page.editor, &theme.styles);
    } else {
        render_canvas_without_cursor(f, rows[1], &page.editor, &theme.styles);
    }
    f.render_widget(
        Paragraph::new(page.message.as_str())
            .wrap(Wrap { trim: true })
            .style(theme.text),
        rows[2],
    );
    let button_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vec![Constraint::Length(3); buttons.len().div_ceil(3)])
        .split(rows[3]);
    for (row, group) in buttons.chunks(3).enumerate() {
        let columns = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(vec![Constraint::Ratio(1, group.len() as u32); group.len()])
            .split(button_rows[row]);
        for (column, (button, label)) in group.iter().enumerate() {
            crate::components::render_button(
                f,
                columns[column],
                label,
                focus.is_focused(&FocusTarget::Button((*button).into())),
                theme,
            );
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn policy_groups_accept_methods_in_any_order() {
        let rule = parse_rule(" totp + password | ssh ").unwrap().unwrap();
        assert_eq!(rule.groups[0].methods, vec![3, 1]);
        assert_eq!(rule.groups[1].methods, vec![2]);
        assert_eq!(show_rule(Some(&rule)), "totp+password|ssh");
        assert!(parse_rule("").unwrap().is_none());
        assert!(parse_rule("password+unknown").is_err());
        assert!(parse_rule("password|").is_err());
    }

    #[test]
    fn policy_durations_are_edited_in_whole_units() {
        for (text, unit, seconds) in [
            ("30", jiff::Unit::Minute, 1_800),
            ("12", jiff::Unit::Hour, 43_200),
            ("90", jiff::Unit::Day, 7_776_000),
        ] {
            assert_eq!(policy_seconds(text, unit).unwrap(), seconds);
            assert_eq!(whole_units(seconds, unit), text);
            // A started unit is not shown as a whole one.
            assert_eq!(whole_units(seconds + 59, unit), text);
        }
        assert_eq!(whole_units(86_399, jiff::Unit::Day), "0");
        assert!(policy_seconds("-1", jiff::Unit::Minute).is_err());
        assert!(policy_seconds("4294967295", jiff::Unit::Hour).is_err());
    }

    #[test]
    fn verification_rejects_missing_or_ambiguous_proof() {
        let mut fields = Fields::new(Mode::Verify);
        assert!(fields.proof().is_err());
        fields.code = "123456".into();
        assert!(matches!(
            fields.proof().unwrap().value,
            Some(common::proto::kompress::auth::second_factor_proof::Value::AuthenticatorCode(_))
        ));
        fields.recovery = "ABCD".into();
        assert!(fields.proof().is_err());
        fields.code.clear();
        assert!(matches!(
            fields.proof().unwrap().value,
            Some(common::proto::kompress::auth::second_factor_proof::Value::RecoveryCode(_))
        ));
    }
}
