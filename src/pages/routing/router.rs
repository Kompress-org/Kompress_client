// src/pages/routing/router.rs
use crate::state::pages::auth::AuthState;
use crate::pages::admin_panel::add_logic::state::AddLogicFormState;
use crate::pages::admin_panel::add_table::state::AddTableFormState;
use crate::pages::admin::AdminState;
use crate::pages::forms::FormState;
use crate::pages::login::LoginFormState;
use crate::pages::register::RegisterFormState;
use crate::pages::intro::IntroState;

#[derive(Debug)]
pub enum Page {
    Intro(IntroState),
    Login(LoginFormState),
    Register(RegisterFormState),
    Admin(AdminState),
    AddLogic(AddLogicFormState),
    AddTable(AddTableFormState),
    Form(String),
}

pub struct Router {
    pub current: Page,
}

impl Router {
    pub fn new() -> Self {
        Self {
            current: Page::Intro(IntroState::default()),
        }
    }

    pub fn navigate(&mut self, page: Page) {
        self.current = page;
    }
}
