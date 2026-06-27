# ============================================================================
# English (en) — SOURCE locale.
#
# This file is the single source of truth for translation keys. Every key that
# exists here MUST also exist in locales/sk/main.ftl and locales/cs/main.ftl.
# Do NOT translate this file. See translations.md for the workflow.
#
# Key naming: <page-or-area>-<element>  (kebab-case, grouped by comment blocks).
# ============================================================================

# --- Common / shared (buttons, generic words used on many pages) ----------
common-ok = OK
common-cancel = Cancel
common-yes = Yes
common-no = No
common-save = Save
common-back = Back
common-submit = Submit
common-confirm = Confirm
common-delete = Delete
common-remove = Remove
common-unknown = Unknown

# --- Login page (src/pages/login) -----------------------------------------
login-title = Login
login-button-login = Login
login-button-return = Return

# --- Register page (src/pages/register) -----------------------------------
register-title = Register
register-button-register = Register
register-button-return = Return
register-optional-fields-hint = * are optional fields

# --- Admin page (src/pages/admin) -----------------------------------------
admin-title = Admin Panel
admin-profiles-title = Profiles
admin-details-title = Details
admin-no-profiles = No profiles
admin-select-profile = Select a profile
admin-btn-add-logic = Add Logic
admin-btn-add-validation = Add Validation
admin-btn-add-rules = Add Rules
admin-btn-add-table = Add Table

# --- Import / Export pages (src/pages/import_export) -----------------------
import-title = Import
import-csv-header-title = CSV Header
import-progress-title = Progress
import-no-header = No header loaded.
export-title = Export
export-data-title = Data
export-no-data = No export data loaded.

# --- Table definition (src/pages/add_table) -------------------------------
add-table-title = Create Table Definition

# --- Logic script (src/pages/add_logic) -----------------------------------
add-logic-title = Add New Logic Script

# --- Column validation (src/pages/add_validation*) ------------------------
add-validation-title = Add Column Validation
validation-rules-title = Rules
validation-rule-type-title = Rule Type
validation-add-rule-title = Add Rule
validation-live-form-title = Live Form
validation-examples-title = Examples
validation-preview-title = Preview

# --- Picker (src/picker) --------------------------------------------------
picker-admin-title = admin objects
picker-admin-placeholder = search tables or use %profile, %table, %dependency, %column, %script
picker-no-admin-objects = No admin objects match this query.
picker-no-columns = No matching table columns found.
picker-loading-rows = Loading matching rows...
picker-no-rows = No rows matched this query.
picker-select-row = Select a row to load it into the form.
picker-no-logic-refs = No logic references are loaded for this table yet.
preview-select-rule = Select a rule in Rules to preview it.

# Object-type scope labels (picker category chips)
object-type-profile = Profile
object-type-table = Table
object-type-dependency = Dependency
object-type-column = Column
object-type-data = Data
object-type-script = Script

# --- Command palette / keybindings picker (src/command_palette) -----------
palette-keybindings-title = Keybindings
palette-search-keybindings = Search keybindings
palette-no-keybindings = No keybindings match this query.

# --- Validation set / rule library pickers (add_validation_set) -----------
picker-search-global-rules = Search global rules
picker-no-global-rules = No global rules match this query.
picker-search-sets-and-rules = Search sets and global rules
picker-no-sets-or-rules = No sets or global rules match this query.

# --- Render / panes (src/ui/handlers/render.rs) ---------------------------
pane-form-buffers-only = This split pane can render form buffers only.

# --- Common dialog buttons (extra) ----------------------------------------
common-discard = Discard
common-continue = Continue
common-menu = Menu
common-exit = Exit
common-import = Import
common-export = Export
common-preview = Preview
button-export-head = Export head

# --- Save / Import / Export result dialogs (async_results, *_logic) --------
dialog-save-success-title = Save successful
dialog-save-failed-title = Save failed
dialog-save-error-title = Save error
dialog-import-success-title = Import successful
dialog-import-failed-title = Import failed
dialog-import-blocked-title = Import blocked
dialog-export-success-title = Export successful
dialog-export-failed-title = Export failed

# --- Status-bar messages (interaction.command_message) --------------------
status-save-failed = Save failed: { $error }
status-import-failed = Import failed: { $error }
status-export-failed = Export failed: { $error }
status-cannot-close-only-pane = Cannot close the only pane
status-splits-form-buffers-only = Splits are currently available for form buffers only
status-split-editor-failed = Failed to create independent editor for split pane
status-loading-table = Fetching data for { $profile }.{ $table }...
status-error-loading-table = Error loading table: { $error }
status-error-loading-data = Error loading data: { $error }
status-new-entry = New entry for { $profile }.{ $table }
status-import-already-complete = Import is already complete for stored progress.
status-export-hint = Set an export path and filename, then export.
status-intro-buffer-reset = Intro buffer reset

# --- Export / import validation (bail!) -----------------------------------
error-export-profile-table-required = Target profile and table are required for export
error-export-preview-profile-table-required = Target profile and table are required for export preview
error-import-profile-required-head = Target profile is required to export an import head
error-csv-empty = CSV file is empty
error-csv-missing-table-column-header = CSV file is missing table or column header row
error-csv-missing-column-header = CSV file is missing column header row
error-csv-header-no-match = CSV header does not match the selected or available import tables
error-import-profile-table-required = Target profile and table are required
error-no-profiles-for-import = No profiles are available for import target inference
error-csv-path-required = CSV path is required
error-no-profile-for-tables = Could not find a profile containing table(s): { $tables }
error-selected-profile-unavailable = Selected profile '{ $name }' is not available

# --- Loading / progress dialogs (show_loading_dialog / show_loading) ------
loading-saving-title = Saving
loading-please-wait = Please wait...
loading-table-title = Loading Table
loading-registering-title = Registering
loading-authentication-title = Authentication
loading-connecting = Connecting to server...
loading-import-title = Import
loading-processing-csv = Processing CSV import...

# --- Auth dialogs (login / register logic) --------------------------------
dialog-login-success-title = Login Success
dialog-login-failed-title = Login Failed
dialog-login-error-title = Login Error
error-username-empty = Username cannot be empty.
dialog-register-success-title = Registration Success
dialog-register-failed-title = Registration Failed

# --- Inline validation / error messages (form save & input checks) --------
error-no-target-table = No target table selected.
error-no-target-table-name = No target table name selected.
error-table-name-empty = Table name cannot be empty.
error-table-needs-column = Table must have at least one column.
error-rule-name-empty = Rule name cannot be empty.
error-set-name-empty = Set name cannot be empty.
error-profile-name-empty = Cannot save: Profile name is empty
status-table-saved = Table '{ $name }' saved successfully.
error-server-save-table = Server failed to save table: { $detail }
error-server-save-table-unknown = Server failed to save table (unknown reason).
error-set-needs-rule-source = Validation set item must provide a rule source.
error-set-needs-one-rule = Validation set must contain at least one rule item.
error-global-rule-name-required = Global Rule Name is required for global rule items.
error-global-rule-not-loaded = Global rule '{ $name }' is not loaded.
error-global-rule-id-not-loaded = Global rule id '{ $id }' is not loaded.
error-global-rule-no-payload = Global rule '{ $name }' has no validation payload.
error-global-rule-id-no-payload = Global rule id '{ $id }' has no validation payload.
error-no-stored-validation-column = No stored validation column selected for removal.
error-validation-set-unavailable = Validation set '{ $name }' is no longer available.
error-global-rule-unavailable = Global validation rule '{ $name }' is no longer available.
error-invalid-boolean = Invalid boolean value '{ $value }'. Use yes or no.
error-must-be-positive-int = { $label } must be a positive integer.
error-unsupported-char-rule = Unsupported character rule kind.
error-rule-value-needs-regex = Rule Value must contain a regex pattern.
error-rule-value-one-char = Rule Value must be exactly one character for Exact character.
error-one-of-one-char = Each One of characters entry must be exactly one character.
error-rule-value-csv = Rule Value must contain comma-separated characters for One of characters.
error-rule-start-required = Rule Start is required for Custom range.
error-rule-end-required = Rule End is required for Custom range.
error-rule-start-gt-end = Rule Start cannot be greater than Rule End.
error-min-gt-max = Min Length cannot be greater than Max Length.
error-mask-char-one = Mask Input Char must be exactly one character.
error-pending-has-no-column = A pending validation assignment has no target column.
error-column-no-source = Column '{ $column }' has no validation source selected.
error-selected-global-rule-no-payload = Selected global rule '{ $name }' has no validation payload.
error-assign-one-column = Assign a validation set or global rule to at least one column.
error-save-clear-pending = Save or clear pending validation assignments before removing stored validation.

# --- Validation library status messages (non-fatal hints) -----------------
status-nothing-selected-assignment = Nothing selected in the validation assignment search.
status-nothing-selected-set = Nothing selected in the validation set library search.
status-remove-stored-first = Remove the stored validation before assigning a different set or rule.
status-select-column-first = Select a column before assigning a validation library item.
status-no-set-draft-waiting = No validation set draft is waiting for this private rule.

# --- Confirmation / action dialogs ----------------------------------------
dialog-delete-column-title = Delete Column
dialog-discard-new-set-title = Discard New Set
dialog-discard-new-set-message = Discard this new set draft and return to the library?
dialog-discard-rule-title = Discard Rule Changes
dialog-discard-rule-message = Discard changes for this selected rule type and return to rule type selection?

# --- Intro page buttons (src/pages/intro) ---------------------------------
intro-btn-continue = Continue
intro-btn-admin = Admin
intro-btn-login = Login
intro-btn-register = Register

# --- Intro / continue-profile dialogs (src/pages/intro) -------------------
dialog-no-profile-selected-title = No Profile Selected
dialog-no-profile-selected-message = Select a profile first from the non-admin page.
dialog-profile-missing-title = Profile Missing
dialog-profile-missing-message = Profile '{ $profile }' is no longer available.
dialog-no-table-title = No Table Available
dialog-no-table-message = Profile '{ $profile }' has no tables to open.
dialog-continue-failed-title = Continue Failed
dialog-continue-failed-message = Could not load { $profile }.{ $table }: { $error }

# --- Field labels (used inside composed messages) -------------------------
field-user-id = User ID
field-username = Username
field-email = Email
field-role = Role
field-rule-start = Rule Start
field-rule-end = Rule End
field-min-length = Min Length
field-max-length = Max Length
register-success-heading = Registration Successful!
login-success-heading = Login Successful!
