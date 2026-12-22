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
common-close = Close
common-yes = Yes
common-no = No
common-save = Save
common-create-new = Create new
common-edit = Edit
common-back = Back
common-submit = Submit
common-confirm = Confirm
common-delete = Delete
common-remove = Remove
common-unknown = Unknown
common-return = Return
common-force-close = Force close
common-logout = Logout

# --- Login page (src/pages/login) -----------------------------------------
login-title = Login
login-button-login = Login
login-button-return = Return
login-button-register = Register
login-server-status = Server: { $endpoint } · connected

# --- Register page (src/pages/register) -----------------------------------
register-title = Register
register-button-register = Register
register-button-return = Return
register-optional-fields-hint = * are optional fields

# --- Change password page (src/pages/change_password) ----------------------
password-title = Change password
password-reset-title = Reset user password
password-button-change = Change password
password-button-reset = Reset password
password-button-return = Return
password-empty-current-hint = Leave current password empty on a freshly seeded account.
password-reset-hint = Enter the username of a lower-ranked account and its new password.
dialog-password-success-title = Password changed
dialog-password-reset-success-title = Password reset
dialog-password-failed-title = Password change failed
dialog-password-reset-failed-title = Password reset failed
dialog-password-error-title = Password error
password-changed-message = Your new password is active.
password-reset-message = The user's new password is active.
field-current-password = Current password
field-new-password = New password
field-confirm-new-password = Confirm new password
error-new-password-empty = New password is required
error-password-mismatch = New passwords do not match
error-reset-username-empty = Username is required
error-not-authenticated = Not authenticated. Please log in again.
error-auth-client-creation = Failed to connect to the auth service.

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
picker-order-by = Order by
picker-select-order = Select an order column and direction.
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
common-print = Print
button-export-head = Export head

# --- Print page (src/pages/print) -----------------------------------------
print-title = Print
print-templates-title = Templates
print-targets-title = Target JSON
print-sources-title = Sources
print-selection-title = Selection
print-no-templates = No print templates found.
print-no-targets = This template declares no input fields.
print-no-form-context = Open this page with :print from a form to map current-row data.
print-select-source-hint = Select a source to map this target.

# --- Save / Import / Export result dialogs (async_results, *_logic) --------
dialog-save-success-title = Save successful
dialog-save-failed-title = Save failed
dialog-row-stale-title = Row changed on the server
dialog-row-id-conflict-title = Row ID already occupied
dialog-row-id-conflict-message = Create this data as a new row with a newly allocated ID?
dialog-save-error-title = Save error
dialog-server-error-title = Server request failed
dialog-computed-refresh-failed-title = Computed value unavailable
dialog-import-success-title = Import successful
dialog-import-failed-title = Import failed
dialog-import-blocked-title = Import blocked
dialog-export-success-title = Export successful
dialog-export-failed-title = Export failed

# --- Status-bar messages (interaction.command_message) --------------------
status-save-failed = Save failed: { $error }
status-save-cancelled = Save cancelled
status-computed-refresh-failed = Computed value is unavailable: { $error }
status-import-failed = Import failed: { $error }
status-export-failed = Export failed: { $error }
status-cannot-close-only-pane = Cannot close the only pane
status-splits-form-buffers-only = Splits are currently available for form buffers only
status-split-editor-failed = Failed to create independent editor for split pane
status-current-row-has-no-preview = Current row has no { $kind } preview.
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
dialog-close-unsaved-buffer-title = Unsaved Changes
dialog-close-unsaved-buffer-message = Throw away unsaved changes and close this buffer?

# --- Intro page buttons (src/pages/intro) ---------------------------------
intro-forms-title = Forms
intro-workspace = Workspace: { $profile }
intro-theme = Theme: { $name }
intro-table-number-hint = Type a table number, then press Enter
intro-table-number-invalid = Table number { $number } is not available.
intro-btn-continue = Open forms
intro-btn-admin = Admin
intro-btn-auth = Authentication
intro-btn-login = Login
intro-btn-register = Register
intro-btn-document-archive = Documents
intro-btn-keybindings = Keybindings
auth-title = Authentication

# --- Intro / continue-profile dialogs (src/pages/intro) -------------------
dialog-no-profile-selected-title = No Profile Selected
dialog-no-profile-selected-message = Select a profile first from the non-admin page.
dialog-profile-missing-title = Profile Missing
dialog-profile-missing-message = Profile '{ $profile }' is no longer available.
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
field-export-path = Export path
field-filename = Filename
field-target-profile = Target profile
field-target-table = Target table
field-csv-path = CSV path
field-set-name = Set Name
field-description = Description
field-display-equation = Display Equation
field-global-rule-name = Global Rule Name
field-item-name = Item Name
field-item-description = Item Description
field-logic-name = Logic Name
field-preset = Preset
field-required = Required
field-count-mode = Count Mode
field-character-rule = Character Rule
field-rule-scope = Rule Scope
field-rule-value = Rule Value
field-allowed-values = Allowed Values
field-allow-empty = Allow Empty
field-case-insensitive = Case Insensitive
field-mask-pattern = Mask Pattern
field-mask-input-char = Mask Input Char
field-mask-storage = Stored Mask
field-external-validation = External Validation
validation-suggest-mask-storage-raw = User input only
validation-suggest-mask-storage-formatted = User input with mask literals
error-mask-storage-mode = Mask storage must be raw or formatted
field-rule-name = Rule Name
field-email-optional = Email (Optional)
field-password-optional = Password (Optional)
field-confirm-password = Confirm Password
field-role-optional = Role (Optional)
field-timezone = Timezone
field-phone-country = Phone country (ISO code)
register-success-heading = Registration Successful!
login-success-heading = Login Successful!

# ============================================================================
# Additions: extracted UI strings (admin dialogs, save/remove errors, picker
# labels, preview panes, add_table headers & validation, status messages).
# ============================================================================
# --- Admin selection dialogs (src/pages/admin) ----------------------------
dialog-no-table-selected-title = No Table Selected
dialog-no-column-selected-title = No Column Selected
admin-select-profile-import-export = Please select a profile first to import or export data.
admin-select-table-import-export = Please select a table first to import or export data.
admin-select-table-for-column = Please select a table first to select a column.
admin-select-profile-for-table = Please select a profile first to select a table.
admin-select-profile-add-logic = Please select a profile first to add logic.
admin-select-table-add-logic = Please select a table first to add logic.
admin-table-unavailable = The selected table is no longer available.
admin-select-column-add-logic = Please select a column first to add logic.
admin-column-unavailable = The selected column is no longer available.
admin-select-profile-add-validation = Please select a profile first to add validation.
admin-select-table-add-validation = Please select a table first to add validation.

# --- Save / Remove error dialogs (add_logic, add_validation, add_table) ----
dialog-remove-error-title = Remove error
dialog-assignment-removed-title = Assignment Removed
dialog-assignment-removed-message = Pending validation assignment removed from selected column.
error-cannot-save-no-target-table = Cannot save: No target table selected
error-cannot-save-logic-name-empty = Cannot save: Logic name is empty
error-cannot-save-target-column = Cannot save: Target column is not selected
error-cannot-save-script-empty = Cannot save: Script content is empty
error-cannot-remove-no-target-table = Cannot remove: No target table selected
error-no-stored-validation-to-remove = Selected column has no stored validation to remove.
error-save-cancel-pending-before-remove = Save or cancel pending assignments before removing stored validation.
error-cannot-save-table-name-empty = Cannot save: Table name is empty
error-cannot-save-no-columns = Cannot save: No columns defined

# --- Command / status messages (dialog_executor, forms) -------------------
status-login-dialog-closed = Login dialog closed
status-logged-out = Logged out successfully
status-import-completed = Import completed.
status-deletion-cancelled = Deletion cancelled.
status-select-profile-retry = Select a profile and try again.
status-rule-changes-kept = Rule changes kept.
status-new-set-draft-kept = New set draft kept.
status-dialog-closed = Dialog closed.
status-input-updated = Input updated.
status-no-changes = No changes to save.
status-entry-updated = Entry updated.
status-entry-created = New entry created.
status-saved-waiting = { $count ->
    [one] Saved. { $count } amount is waiting for an exchange rate. Show it with { $command }
   *[other] Saved. { $count } amounts are waiting for an exchange rate. Show them with { $command }
}
status-goto-definition-row = Opened { $table } row { $id }.
status-goto-definition-new = Opened a new row in { $table }.
status-goto-definition-unavailable = This field does not reference another table.

# --- Logic references picker (add_logic) ----------------------------------
picker-logic-refs-title = logic references
picker-logic-refs-placeholder = search columns or use %table, %column, %kind
picker-no-logic-refs-match = No script references match this query.
object-type-kind = Kind
object-type-target = Target
picker-target-column = Target column { $column }

# --- Add logic preview pane (add_logic/ui) --------------------------------
add-logic-script-preview = Script Preview
add-logic-press-enter-pane = Press Enter to open the script pane
add-logic-insert-mode-hint = Use i/a inside the pane to enter insert mode

# --- Validation set buttons & preview panes (add_validation_set) ----------
validation-set-btn-new-set = New Set
validation-set-btn-save-set = Save Set
validation-set-btn-unselect = Unselect
validation-set-btn-private-rule = Private Rule
validation-set-btn-global-rule = Global Rule
validation-set-rule-preview-title = Rule Preview
validation-set-set-preview-title = Set Preview
validation-set-scope-global-rule = Global Rule
validation-set-scope-validation-set = Validation Set
validation-set-kind-set = Validation set
validation-set-kind-global-rule = Global rule
validation-set-no-description = No description
validation-set-rule-count = { $count ->
    [one] { $count } rule
   *[other] { $count } rules
}
validation-set-preview-pane = Preview
validation-set-no-rule-selected = No rule selected.
validation-set-no-rules-preview = No rules to preview.
validation-set-preview-unavailable = Preview unavailable: { $error }
validation-set-set-rules-pane = Set Rules
validation-set-global-rules-pane = Global Rules
validation-set-library-pane = Library
validation-set-no-private-global-loaded = No private or global rules loaded.
validation-set-no-sets-or-rules-loaded = No sets or global rules loaded.
validation-set-select-library-preview = Select a set or global rule in Library to preview it.

# --- Add table UI headers & empty states (add_table/ui) -------------------
table-header-index = Index
table-header-name = Name
table-header-type = Type
table-header-mode = Mode
table-header-table = Table
table-header-sel = Sel
table-header-column = Column
table-header-option = Option
table-header-created-by = Created by
table-no-columns = No columns
table-no-existing-tables = No existing tables
table-no-user-columns = No user columns

# --- Add table field labels & inline validation (add_table) ---------------
field-profile-name = Profile name
field-table-name = Table name
field-column-name = Column name
error-table-name-conflict = A table named '{ $table }' already exists in profile '{ $profile }'. Choose a different table name.
error-add-column-first = Add at least one column before continuing
error-column-prefixed = Column '{ $column }': { $error }
error-both-name-type-required = Both column name and type are required
error-column-name-exists = Column name already exists
error-no-columns-marked = No columns marked. Select columns with [*] to delete them.
status-column-added = Column '{ $column }' added successfully
status-columns-deleted = { $count ->
    [one] Deleted { $count } column
   *[other] Deleted { $count } columns
}
error-profile-name-reserved = Profile name is reserved and cannot be used
error-identifier-empty = { $label } cannot be empty
error-identifier-whitespace = { $label } cannot have leading or trailing whitespace
error-identifier-underscore = { $label } cannot start with underscore
error-identifier-number = { $label } cannot start with a number
error-identifier-too-long = { $label } exceeds the 63 character limit
error-identifier-charset = { $label } can only contain lowercase letters, numbers, and underscores
error-identifier-reserved-table = { $label } cannot be 'id', 'deleted', 'created_at', 'row_revision' or end with '_id'
error-invalid-field-type = Invalid field type: { $type }
error-precision-min = Precision must be >= 1
error-scale-gt-precision = Scale cannot be > precision
error-decimal-arg-signs = { $label } cannot have explicit positive/negative signs
error-decimal-arg-whole = { $label } must be a whole number
error-decimal-arg-leading-zeros = { $label } cannot have leading zeros
error-decimal-arg-invalid-chars = { $label } contains invalid characters
error-decimal-arg-invalid = Invalid { $label }

# --- Export / CSV parse errors (bail!) ------------------------------------
error-export-path-missing = Export path '{ $path }' does not exist
error-csv-unterminated-quote = CSV record has an unterminated quoted field

# ============================================================================
# Round 2 additions: import progress labels, buffer close messages, stored-
# validation dialog, and rule-preview example captions.
# ============================================================================

# --- Stored validation dialog / import progress / buffer close ------------
dialog-stored-validation-title = Stored Validation
import-csv-headers-row = CSV import headers
import-progress-status = Status:
import-progress-rows = Rows staged:
import-progress-inserted = Rows committed:
import-progress-last-id = Last source id:
import-progress-last-error = Last error:
status-closed-returned-intro = Closed '{ $name }' - returned to Intro
status-closed-buffer = Closed '{ $name }'
status-buffer-close-failed = Buffer '{ $name }' could not be closed

# --- Rule preview example captions (src/components/rule_preview.rs) --------
rp-empty = Empty
rp-at-min = At min
rp-too-short = Too short
rp-above-min = Above min
rp-at-max = At max
rp-too-long = Too long
rp-allowed = Allowed
rp-other = Other
rp-mask = Mask
rp-fits = Fits
rp-short = Short
rp-overflow = Overflow
rp-check = Check
rp-result = Result
rp-unavailable = Unavailable
rp-rejected = Rejected
rp-pass = Pass
rp-fail = Fail
rp-blocked-required = blocked: required
rp-passes = passes
rp-fails-below = fails below { $limit }{ $unit }
rp-fails-above = fails above { $limit }{ $unit }
rp-blocked-not-allowed = blocked: not allowed
rp-blocked = blocked
rp-slot = slot '{ $char }'
rp-incomplete-display = incomplete display
rp-extra-input-ignored = extra input ignored
rp-pending-external = pending external check
rp-external-disabled = external check disabled
rp-updates-field = updates field state
rp-stays-pending = stays pending
rp-all-digits = all digits
rp-a-blocked = A is blocked
rp-letters-only = letters only
rp-7-blocked = 7 is blocked
rp-letters-digits = letters and digits
rp-dash-blocked = - is blocked
rp-exact-match = exact match
rp-needs = needs { $char }
rp-listed-value = listed value
rp-not-listed = not listed
rp-matches = matches { $pattern }
rp-outside-pattern = outside pattern
rp-outside-rule = outside rule
rp-checked-at = checked at { $scope }

# ============================================================================
# Round 3 additions.
# ============================================================================

# --- Admin profile/table panes (admin/admin/ui, admin/main/ui) ------------
common-na = N/A
admin-all-profiles = All Profiles
admin-select-table-first = Select a table first.
admin-no-user-columns = No available user columns.
admin-no-profile-structure = No profile structure available.
admin-tables-heading = Tables
admin-no-tables = No tables available.
admin-depends-none = depends on: none
admin-depends-on = depends on: { $deps }
admin-press-enter-profile = Press Enter to select or deselect this profile.
admin-profile-label = Profile:
status-picker-data-failed = Failed to prepare picker data: { $error }

# --- Form events / navigation (forms/event, forms/logic, forms/validation) -
status-nothing-reverted = Nothing reverted.
status-unsaved-changes = Unsaved changes. Save (Ctrl+S) or Revert (Ctrl+R) before navigating.
error-validation-char-constraint = Validation failed for column '{ $column }': character '{ $char }' at raw position { $position } does not satisfy the configured constraint

# --- Form picker (forms/picker) -------------------------------------------
picker-current-table-title = { $table } rows
picker-profile-rows-title = { $profile } profile rows
picker-loading-latest-rows = Loading latest rows...
picker-type-to-search = Type to search this profile.
picker-no-reference-targets = No reference targets match this query.
picker-no-target-columns = No target columns match this query.
picker-search-failed = Search failed: { $error }
picker-search-failed2 = Picker search failed: { $error }

# --- Validation set fallbacks / markers (add_validation_set/ui) -----------
common-unnamed = (unnamed)
validation-set-no-description-inline = no description
validation-set-private-tag = [PRIVATE]

# --- Add logic editor hint (add_logic/ui) ---------------------------------
add-logic-script-hint = Script  @column  @table.column

# --- Command-line feedback (bottom_panel/handler) -------------------------
cmdline-incomplete = [Incomplete]
cmdline-unknown = [Unknown: { $cmd }]
cmdline-invalid-path = [Invalid Path Format]
cmdline-load-error = [Load Error: { $error }]

# --- Import / export status & errors (import/logic) -----------------------
status-preview-failed = Preview failed: { $error }
status-export-head-failed = Export head failed: { $error }
error-export-head-dir = Failed to create export head directory '{ $path }'
error-export-head-file = Failed to create export head file '{ $path }'

# --- Picker / column load status (picker/logic, picker/object) ------------
status-load-columns-failed = Failed to load columns for '{ $table }': { $error }
status-row-search-failed = Row search failed: { $error }

# --- Validation suggestion display names (add_validation/data) -------------
validation-suggest-characters = Characters
validation-suggest-bytes = Bytes
validation-suggest-display-width = Display width
validation-suggest-custom = Custom
validation-suggest-required-text = Required text
validation-suggest-exact-10 = Exact 10 digits
validation-suggest-phone = Phone number (10 digits)
validation-suggest-enum-list = Allowed values list
validation-suggest-none = None
validation-suggest-alphabetic = Alphabetic
validation-suggest-numeric = Numeric
validation-suggest-alphanumeric = Alphanumeric
validation-suggest-exact-char = Exact character
validation-suggest-one-of = One of characters
validation-suggest-regex = Regex
validation-suggest-all-chars = All characters
validation-suggest-first-char = First character
validation-suggest-custom-range = Custom range

# --- Add validation page (data/state/loader/ui/logic) ---------------------
validation-source-set = SET { $name }
validation-source-rule = RULE { $name }
validation-stored-label = stored validation
validation-no-columns-table = No columns found for this table.
validation-loaded-no-validations = Loaded { $columns } columns. No stored validations for this table.
validation-loaded-simplified = Loaded { $columns } columns and { $validations } validations. Some advanced rules were simplified for '{ $column }'.
validation-loaded = Loaded { $columns } columns and { $validations } validations.
validation-invalid-count-mode = Invalid count mode '{ $mode }'. Use chars, bytes, or display_width.
validation-multiple-patterns-warning = Loaded validation has multiple pattern rules; the editor shows only the first one.
validation-remove-failed = Failed to remove validation for column '{ $column }': { $error }
validation-removed-stored = Removed stored validation for column '{ $column }'.
validation-select-set-or-rule = Select a set or global rule.
validation-table-id = ID { $id }
validation-not-selected = Not Selected
validation-no-pending = No pending assignment
validation-header-profile = Profile: { $profile }
validation-header-table = Table: { $table }
validation-header-column = Column: { $column }  Assignment: { $assignment }

# --- Add validation rule page (state/ui/logic) ----------------------------
validation-rule-btn-save-inline = Save Inline
validation-rule-btn-save-global = Save Global
validation-rule-title-private = Add Rule - Private To Set
validation-rule-title-global = Add Rule - Global
validation-rule-global = global
validation-rule-header-profile = Profile: { $profile }
validation-rule-header-target = Target: { $target }
validation-rule-target-private = inline/private set rule or global reusable rule
validation-rule-target-global = global reusable rule
validation-rule-saved = Validation rule '{ $name }' saved.
validation-rule-save-failed = Validation rule '{ $name }' could not be saved.

# --- Add validation set duplicate-rule errors (add_validation_set/logic) ---
validation-set-duplicate-rule = Validation set contains duplicate rule '{ $name }'.
validation-set-duplicate-rule-id = Validation set contains duplicate rule id '{ $id }'.

forms-fx-title = Currency revaluation rules
forms-fx-account = Foreign-currency account
forms-fx-mode = Revaluation mode
forms-fx-reason = Reason for not applying revaluation
forms-fx-adjustment = Valuation adjustment account
forms-fx-gain = Exchange gain account
forms-fx-loss = Exchange loss account
forms-fx-policy = Exchange-rate policy
forms-fx-source = Rate provider (optional)
forms-fx-period = Revalue at
forms-fx-mode-manual = Manual — I will post adjustments myself
forms-fx-mode-automatic = Automatic — generate adjustments when closing
forms-fx-mode-not-applicable = Not applicable — a reason is required
forms-fx-policy-official = Official published rates
forms-fx-policy-custom = Saved custom rates
forms-fx-period-year = Year-end closing
forms-fx-period-every = Every period closing
forms-fx-currency-help = Choose the account currency. For a foreign-currency account, add its decision in fx_rules before closing.
forms-fx-account-help = Select the foreign-currency account using suggestions. Open its linked record with go-to-definition. A saved rule cannot be moved to another account.
forms-fx-adjustment-help = Automatic only: select a dedicated book-currency account that holds this account’s valuation adjustments.
forms-fx-destination-help = Automatic only: select a book-currency posting account. Adjustment, gain and loss accounts must be distinct.
forms-fx-reason-help = Not applicable requires a reason explaining why this account does not need revaluation.
forms-fx-policy-help = Automatic only: choose official published rates or saved custom rates using suggestions.
forms-fx-source-help = Optional provider identifier. Leave empty to use the configured rate provider. Clear this field for Manual or Not applicable.
forms-fx-period-help = Automatic only: year-end or every period closing. Empty means year-end. Clear this field for Manual or Not applicable.
forms-fx-manual-help = Manual: you calculate and post adjustments yourself. Closing does not verify that you posted them. Clear automatic settings.
forms-fx-automatic-help = Automatic: closing previews and posts adjustments; reopening reverses them. Select the three destination accounts and rate policy.
forms-fx-not-applicable-help = Not applicable: no automatic adjustment. Enter a reason and clear automatic settings.
forms-fx-unconfigured-help = Choose Manual, Automatic, or Not applicable using suggestions. Missing decisions block closing.
forms-fx-select-account = Select a foreign-currency account from the account suggestions.
forms-fx-reason-required = Enter a reason for Not applicable.
forms-fx-mode-required = Choose Manual, Automatic, or Not applicable.
forms-fx-destinations-required = Automatic revaluation requires adjustment, gain and loss accounts. Select each using suggestions.
forms-fx-destinations-distinct = Adjustment, gain and loss accounts must be distinct.
forms-fx-policy-required = Choose Official published rates or Saved custom rates.
forms-fx-period-invalid = Choose Year-end closing or Every period closing.
forms-fx-clear-automatic = Clear adjustment, gain, loss, rate policy, provider and period fields before using Manual or Not applicable.

# Keybindings page
keybindings-page-title-preset = Keybindings · { $preset }
keybindings-page-invalid-group = Invalid config
keybindings-page-invalid-entry = Invalid entry
keybindings-page-invalid-error = { $error }
keybindings-page-invalid-status = ⚠ invalid
keybindings-page-conflict = ⚠ conflict
keybindings-page-shadowed = shadowed
keybindings-page-line = line { $line }
keybindings-page-source-default = default
keybindings-page-source-config = config
keybindings-page-count = { $shown } of { $total }
keybindings-page-problem-count = ⚠ { $count } { $count ->
    [one] problem
   *[other] problems
    }
keybindings-page-search-hint = { $key } search
keybindings-page-query = / { $query }
keybindings-page-empty = Nothing matches.
keybindings-page-help-search = search
keybindings-page-help-problems = problems
keybindings-page-help-config = my config
keybindings-page-help-mode = mode
keybindings-page-help-clear = clear
keybindings-page-help-press = press key
keybindings-page-help-fold = fold
keybindings-page-help-back = back
keybindings-page-search-help = Type to search · ↑/↓ move · Enter list · Esc clear search
keybindings-page-press-help = Press keys to look up · Esc leaves (Esc cannot be looked up)
keybindings-page-lookup = Key: { $keys }
keybindings-page-lookup-row = { $mode }  { $action }  { $keys }  { $source } { $prefix }
keybindings-page-prefix = (starts with this key)
keybindings-page-location = [{ $section }] line { $line }
keybindings-page-also = Also bound to { $action } at { $location }.
keybindings-page-also-default = Also bound to { $action } by default.
keybindings-page-also-config = Also bound to { $action } in your config.
keybindings-page-default-was = Default was { $keys }.
keybindings-page-fix-conflict = Fix: remove one of the conflicting bindings, then restart the client.
keybindings-page-fix-invalid = Fix: correct the config entry, then restart the client.
keybindings-page-restart = Restart the client after changing the config.
keybindings-page-suggestion = Did you mean { $action }?
keybindings-page-macro = Action macro
keybindings-page-shadow = { $first } in { $winner } hides { $shadowed } in { $mode }.
keybindings-page-overlap = In { $mode }, { $first } and editor action { $second } share this key. Routing: { $routing }.
keybindings-page-override = In { $mode }, your config replaces { $default } with { $user }.
keybindings-page-keymap-first = application binding first
keybindings-page-canvas-first = editor binding first
keybindings-page-sticky-first = active editor sequence first

posting-template-select = Choose a template
posting-template-none = No active templates in this profile
posting-template-search = Search
posting-template-document = Document number
posting-template-date = Tax point date
posting-template-preview = Preview
posting-template-post = Post rows
posting-template-account = Account
posting-template-side = Side
posting-template-amount = Amount
posting-template-values = Extra values
posting-template-debit = Debit
posting-template-credit = Credit
posting-template-rows = Rows
posting-template-totals = Totals
posting-template-invalid-kind = Invalid template input kind
posting-template-invalid-side = Invalid posting side
posting-template-document-required = Enter a document number
posting-template-invalid-date = Enter a valid date (YYYY-MM-DD)
posting-template-required = Required value
posting-template-invalid-record = Enter a positive row ID
posting-template-missing-money = Missing monetary value
posting-template-no-picker = no picker
posting-template-table-missing = Linked table was not found
posting-template-closed = Return to the template page
posting-template-save-again = Preview ready. Save again to post.
posting-template-stale = Preview is stale. Save to refresh it.
posting-template-missing-preview = No preview. Save to preview the rows.
posting-template-posted = Posted { $rows } rows to { $table }.
posting-template-discard-title = Discard template draft?
posting-template-discard-message = This posting form has unsaved changes.
posting-template-keep-editing = Keep editing
posting-template-discard = Discard

intro-btn-posting-templates = Posting templates
posting-template-select-profile = Select a profile to open posting templates.

conversion-required = Required
conversion-convert = Convert
conversion-target = Target currency
conversion-name = Generated column name (optional)
conversion-date = Date from
conversion-group = Rate column
conversion-rate-definition = Exchange rate
conversion-rate-in-use = A money column uses this rate. Remove that conversion first.
journal-short-debit = Debit short by { $amount }
journal-short-credit = Credit short by { $amount }
journal-invalid-balance = Invalid journal balance
formula-new-records = New formulas apply only to new records.
record-change-review = Review record changes
record-change-inputs = Changed inputs
record-change-revert = Undo { $field }
record-change-manual = To choose a custom rate, cancel this review and change the rate mode in the draft.
record-change-more = { $count ->
    [one] and { $count } more record that only reads the changed value.
   *[other] and { $count } more records that only read the changed value.
}
record-state-waiting = Waiting
record-state-invalid = Invalid
record-changed = This record changed. Reload to see the current values.
record-reload-required = Saved. Reload to see the current values.
conversion-refresh-help = Use :exchange-rates refresh <rate column> on an editable record with a local rate.
conversion-rate-changed = Rate for { $date }: you used { $used }, it is now { $current }.
conversion-rate-changed-review = Review the change with :exchange-rates refresh { $column }
conversion-rate-changed-kept = The amounts of this record stay as they are.
conversion-group-mismatch = Use the same currencies and date column for a shared rate.
conversion-owner-link = Owner link
conversion-posting-link = Post converted amount through
conversion-posting-target = Converted ledger column
conversion-owner-required = Choose an owner link to inherit its rate.
conversion-group-inherited = Rate from owner
conversion-date-required = Add a required DATE column first; conversion needs one.
conversion-date-in-use = This date column is used by a conversion.
conversion-read-only = Read-only
conversion-amount = Converted amount
conversion-proof = Conversion proof
posting-link = Post through link
posting-target = Post into column
posting-date = Post date from
posting-link-missing = Choose a link column of this table to post through.
posting-target-missing = Name the ledger column to post into.
posting-date-required = Text posts need a required DATE column to date them.
link-mode-invalid = Link mode must be LOOKUP or COPIED.
linked-value-mode-needs-copied = Link { $link } is COPIED, so values read through it must be COPIED too.
posting-column-in-use = This column is used by a ledger posting.

conversion-nothing-used = No exchange rate used

conversion-info-converts-to = Converts to
conversion-info-accounting-currency = Accounting currency
conversion-info-date-from = Date from
conversion-info-status = Status
conversion-info-waiting = Waiting for amount, currency or date
conversion-info-nothing = Nothing to convert (already { $currency })
conversion-info-will-convert = Will convert
conversion-info-details = Details
conversion-info-unavailable = Unavailable
conversion-info-original = Original
conversion-info-converted = Converted
conversion-info-rate = Rate
conversion-info-source = Source
conversion-info-method = Method
conversion-info-basis-date = Basis date
conversion-info-rate-date = Rate date
conversion-info-reason = Reason
conversion-info-by = By
conversion-info-at = At
conversion-info-proof = Proof
conversion-info-next = Next
rate-menu-title = Exchange rates: { $profile }
rate-menu-default = default { $source }

rate-command-description = Inspect profile rates, or add a direct currency/source record
rate-command-inspect = Inspect exchange-rate settings
rate-source-ready = Ready
rate-source-pending = Backfill pending
rate-command-shown = Exchange-rate settings are in the data menu
rate-command-added = Added { $currency }/{ $source } to { $profile } (default source: { $default })
rate-command-usage = Usage: exchange-rates PROFILE [FOREIGN_CURRENCY SOURCE [default]]
rate-command-failed = Exchange-rate settings failed: { $error }
rate-menu-enabled-sources = Enabled sources
rate-waiting = Waiting for rate
rate-waiting-next = Change the row’s rate mode or save the row again

healthcheck-title = Rows waiting for a rate
healthcheck-description = Find rows waiting for an exchange rate
healthcheck-ready = Everything has a rate
healthcheck-cut-off = Rows waiting for a rate — list cut off
healthcheck-search = Search waiting rows
healthcheck-table = Table
healthcheck-record = Record
healthcheck-column = Amount column
healthcheck-amount = Amount
healthcheck-target = Target currency
healthcheck-date = Date
healthcheck-publication = Awaiting publication
healthcheck-coverage = Awaiting synchronization
healthcheck-unsupported = Unsupported currency
healthcheck-custom = Missing custom rate
healthcheck-owner = Select the exchange rate on the owner record
healthcheck-accept = Ready for acceptance
healthcheck-invalid = Unknown conversion status
healthcheck-usage = Usage: healthcheck [profile]; select a profile first
healthcheck-failed = Healthcheck failed: { $error }
rate-preview-review = Review the rate preview before saving.

import-failure-error = error
import-failure-file = file
import-failure-database = database
import-failure-help = help
import-failure-script = script
import-failure-inputs = inputs
import-failure-from = from
import-failure-row-shown = { $table }:{ $id } shown as "{ $label }"
import-failure-row-plain = { $table }:{ $id }
import-failure-aggregate = { $operation }({ $table }.{ $column }) over { $count } rows = { $value }
import-failure-row = row
import-failure-column = column
import-failure-empty = (empty)

column-required-by = needed by { $columns }

add-logic-enforcement-strict = Strict
add-logic-enforcement-overridable = Overridable
forms-stale-manual = manual
forms-stale-automatic = automatic
forms-script-override = Override { $actual } · Expected { $expected } · :reset_calculated
forms-copied-override = Overridden { $actual } · Copied { $expected } · :reset_calculated

rate-mode-automatic = Automatic (ECB)
rate-mode-ecb_for_date = ECB for a date
rate-mode-manual = Manual
fx-rate-from = Rate from { $date }
fx-later-date = The exchange rate date is after the document date.
