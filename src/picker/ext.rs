// src/picker/ext.rs
//
// Typed accessors for the client's mode payloads. The generic library exposes a
// single opaque `mode: Option<M>`; this trait recovers the ergonomic
// per-variant getters/setters the client code was written against.

use super::{
    AddLogicPickerState, AdminObjectPickerState, ClientPickerMode, DocumentPickerState,
    FormPickerState, PickerData,
};

pub trait ClientPickerExt {
    fn set_form_mode(&mut self, state: FormPickerState);
    fn set_admin_object_mode(&mut self, state: AdminObjectPickerState);
    fn set_add_logic_mode(&mut self, state: AddLogicPickerState);
    fn set_document_mode(&mut self, state: DocumentPickerState);
    fn set_keybindings_mode(&mut self);

    /// Whether this is the keybinding reference picker.
    fn is_keybindings_mode(&self) -> bool;

    fn form_mode_ref(&self) -> Option<&FormPickerState>;
    fn form_mode_mut(&mut self) -> Option<&mut FormPickerState>;

    fn admin_object_mode_ref(&self) -> Option<&AdminObjectPickerState>;
    fn admin_object_mode_mut(&mut self) -> Option<&mut AdminObjectPickerState>;

    fn add_logic_mode_ref(&self) -> Option<&AddLogicPickerState>;
    fn add_logic_mode_mut(&mut self) -> Option<&mut AddLogicPickerState>;

    fn document_mode_ref(&self) -> Option<&DocumentPickerState>;
}

impl ClientPickerExt for PickerData {
    fn set_form_mode(&mut self, state: FormPickerState) {
        self.set_mode(ClientPickerMode::FormRows(state));
    }

    fn set_admin_object_mode(&mut self, state: AdminObjectPickerState) {
        self.set_mode(ClientPickerMode::AdminObjects(state));
    }

    fn set_add_logic_mode(&mut self, state: AddLogicPickerState) {
        self.set_mode(ClientPickerMode::AddLogicReferences(state));
    }

    fn set_document_mode(&mut self, state: DocumentPickerState) {
        self.set_mode(ClientPickerMode::Documents(state));
    }

    fn set_keybindings_mode(&mut self) {
        self.set_mode(ClientPickerMode::Keybindings);
    }

    fn is_keybindings_mode(&self) -> bool {
        matches!(self.mode_ref(), Some(ClientPickerMode::Keybindings))
    }

    fn form_mode_ref(&self) -> Option<&FormPickerState> {
        match self.mode_ref()? {
            ClientPickerMode::FormRows(state) => Some(state),
            _ => None,
        }
    }

    fn form_mode_mut(&mut self) -> Option<&mut FormPickerState> {
        match self.mode_mut()? {
            ClientPickerMode::FormRows(state) => Some(state),
            _ => None,
        }
    }

    fn admin_object_mode_ref(&self) -> Option<&AdminObjectPickerState> {
        match self.mode_ref()? {
            ClientPickerMode::AdminObjects(state) => Some(state),
            _ => None,
        }
    }

    fn admin_object_mode_mut(&mut self) -> Option<&mut AdminObjectPickerState> {
        match self.mode_mut()? {
            ClientPickerMode::AdminObjects(state) => Some(state),
            _ => None,
        }
    }

    fn add_logic_mode_ref(&self) -> Option<&AddLogicPickerState> {
        match self.mode_ref()? {
            ClientPickerMode::AddLogicReferences(state) => Some(state),
            _ => None,
        }
    }

    fn add_logic_mode_mut(&mut self) -> Option<&mut AddLogicPickerState> {
        match self.mode_mut()? {
            ClientPickerMode::AddLogicReferences(state) => Some(state),
            _ => None,
        }
    }

    fn document_mode_ref(&self) -> Option<&DocumentPickerState> {
        match self.mode_ref()? {
            ClientPickerMode::Documents(state) => Some(state),
            _ => None,
        }
    }
}
