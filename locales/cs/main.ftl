# ============================================================================
# Czech (cs) locale. Keys must stay identical to locales/en/main.ftl.
# Only the values (right of "=") are translated. See translations.md.
# ============================================================================

# --- Common / shared (buttons, generic words used on many pages) ----------
common-ok = OK
common-cancel = Zrušit
common-yes = Ano
common-no = Ne
common-save = Uložit
common-back = Zpět
common-submit = Odeslat
common-confirm = Potvrdit
common-delete = Smazat
common-remove = Odebrat
common-unknown = Neznámé

# --- Login page (src/pages/login) -----------------------------------------
login-title = Přihlášení
login-button-login = Přihlásit se
login-button-return = Zpět

# --- Register page (src/pages/register) -----------------------------------
register-title = Registrace
register-button-register = Registrovat se
register-button-return = Zpět
register-optional-fields-hint = * jsou volitelná pole

# --- Admin page (src/pages/admin) -----------------------------------------
admin-title = Administrace
admin-profiles-title = Profily
admin-details-title = Podrobnosti
admin-no-profiles = Žádné profily
admin-select-profile = Vyberte profil
admin-btn-add-logic = Přidat logiku
admin-btn-add-validation = Přidat validaci
admin-btn-add-rules = Přidat pravidla
admin-btn-add-table = Přidat tabulku

# --- Import / Export pages (src/pages/import_export) -----------------------
import-title = Import
import-csv-header-title = Hlavička CSV
import-progress-title = Průběh
import-no-header = Není načtena žádná hlavička.
export-title = Export
export-data-title = Data
export-no-data = Nejsou načtena žádná data k exportu.

# --- Table definition (src/pages/add_table) -------------------------------
add-table-title = Vytvořit definici tabulky

# --- Logic script (src/pages/add_logic) -----------------------------------
add-logic-title = Přidat nový logický skript

# --- Column validation (src/pages/add_validation*) ------------------------
add-validation-title = Přidat validaci sloupce
validation-rules-title = Pravidla
validation-rule-type-title = Typ pravidla
validation-add-rule-title = Přidat pravidlo
validation-live-form-title = Živý formulář
validation-examples-title = Příklady
validation-preview-title = Náhled

# --- Picker (src/picker) --------------------------------------------------
picker-admin-title = administrační objekty
picker-admin-placeholder = hledejte tabulky nebo použijte %profile, %table, %dependency, %column, %script
picker-no-admin-objects = Žádné administrační objekty neodpovídají tomuto dotazu.
picker-no-columns = Nebyly nalezeny žádné odpovídající sloupce tabulky.
picker-loading-rows = Načítají se odpovídající řádky...
picker-no-rows = Žádné řádky neodpovídají tomuto dotazu.
picker-select-row = Vyberte řádek pro načtení do formuláře.
picker-no-logic-refs = Pro tuto tabulku zatím nejsou načteny žádné odkazy na logiku.
preview-select-rule = Vyberte pravidlo v Pravidlech pro zobrazení náhledu.

# Object-type scope labels (picker category chips)
object-type-profile = Profil
object-type-table = Tabulka
object-type-dependency = Závislost
object-type-column = Sloupec
object-type-data = Data
object-type-script = Skript

# --- Command palette / keybindings picker (src/command_palette) -----------
palette-keybindings-title = Klávesové zkratky
palette-search-keybindings = Hledat klávesové zkratky
palette-no-keybindings = Žádné klávesové zkratky neodpovídají tomuto dotazu.

# --- Validation set / rule library pickers (add_validation_set) -----------
picker-search-global-rules = Hledat globální pravidla
picker-no-global-rules = Žádná globální pravidla neodpovídají tomuto dotazu.
picker-search-sets-and-rules = Hledat sady a globální pravidla
picker-no-sets-or-rules = Žádné sady ani globální pravidla neodpovídají tomuto dotazu.

# --- Render / panes (src/ui/handlers/render.rs) ---------------------------
pane-form-buffers-only = Tento rozdělený panel dokáže zobrazit pouze formulářové buffery.

# --- Common dialog buttons (extra) ----------------------------------------
common-discard = Zahodit
common-continue = Pokračovat
common-menu = Nabídka
common-exit = Ukončit
common-import = Import
common-export = Export
common-preview = Náhled
button-export-head = Exportovat hlavičku

# --- Save / Import / Export result dialogs (async_results, *_logic) --------
dialog-save-success-title = Uložení úspěšné
dialog-save-failed-title = Uložení selhalo
dialog-save-error-title = Chyba uložení
dialog-import-success-title = Import úspěšný
dialog-import-failed-title = Import selhal
dialog-import-blocked-title = Import zablokován
dialog-export-success-title = Export úspěšný
dialog-export-failed-title = Export selhal

# --- Status-bar messages (interaction.command_message) --------------------
status-save-failed = Uložení selhalo: { $error }
status-import-failed = Import selhal: { $error }
status-export-failed = Export selhal: { $error }
status-cannot-close-only-pane = Nelze zavřít jediný panel
status-splits-form-buffers-only = Rozdělení je momentálně dostupné pouze pro formulářové buffery
status-split-editor-failed = Nepodařilo se vytvořit samostatný editor pro rozdělený panel
status-loading-table = Načítají se data pro { $profile }.{ $table }...
status-error-loading-table = Chyba při načítání tabulky: { $error }
status-error-loading-data = Chyba při načítání dat: { $error }
status-new-entry = Nový záznam pro { $profile }.{ $table }
status-import-already-complete = Import je již dokončen pro uložený průběh.
status-export-hint = Nastavte cestu a název souboru pro export, poté exportujte.
status-intro-buffer-reset = Úvodní buffer obnoven

# --- Export / import validation (bail!) -----------------------------------
error-export-profile-table-required = Pro export je nutný cílový profil a tabulka
error-export-preview-profile-table-required = Pro náhled exportu je nutný cílový profil a tabulka
error-import-profile-required-head = Pro export hlavičky importu je nutný cílový profil
error-csv-empty = Soubor CSV je prázdný
error-csv-missing-table-column-header = V souboru CSV chybí řádek hlavičky tabulky nebo sloupce
error-csv-missing-column-header = V souboru CSV chybí řádek hlavičky sloupce
error-csv-header-no-match = Hlavička CSV neodpovídá vybraným ani dostupným tabulkám importu
error-import-profile-table-required = Je nutný cílový profil a tabulka
error-no-profiles-for-import = Nejsou dostupné žádné profily pro odvození cíle importu
error-csv-path-required = Je nutná cesta k souboru CSV
error-no-profile-for-tables = Nepodařilo se najít profil obsahující tabulky: { $tables }
error-selected-profile-unavailable = Vybraný profil '{ $name }' není dostupný

# --- Loading / progress dialogs (show_loading_dialog / show_loading) ------
loading-saving-title = Ukládá se
loading-please-wait = Čekejte prosím...
loading-table-title = Načítá se tabulka
loading-registering-title = Registruje se
loading-authentication-title = Ověřování
loading-connecting = Připojuje se k serveru...
loading-import-title = Import
loading-processing-csv = Zpracovává se import CSV...

# --- Auth dialogs (login / register logic) --------------------------------
dialog-login-success-title = Přihlášení úspěšné
dialog-login-failed-title = Přihlášení selhalo
dialog-login-error-title = Chyba přihlášení
error-username-empty = Uživatelské jméno nemůže být prázdné.
dialog-register-success-title = Registrace úspěšná
dialog-register-failed-title = Registrace selhala

# --- Inline validation / error messages (form save & input checks) --------
error-no-target-table = Není vybrána cílová tabulka.
error-no-target-table-name = Není vybrán název cílové tabulky.
error-table-name-empty = Název tabulky nemůže být prázdný.
error-table-needs-column = Tabulka musí mít alespoň jeden sloupec.
error-rule-name-empty = Název pravidla nemůže být prázdný.
error-set-name-empty = Název sady nemůže být prázdný.
error-profile-name-empty = Nelze uložit: název profilu je prázdný
status-table-saved = Tabulka '{ $name }' byla úspěšně uložena.
error-server-save-table = Serveru se nepodařilo uložit tabulku: { $detail }
error-server-save-table-unknown = Serveru se nepodařilo uložit tabulku (neznámý důvod).
error-set-needs-rule-source = Položka validační sady musí poskytnout zdroj pravidla.
error-set-needs-one-rule = Validační sada musí obsahovat alespoň jednu položku pravidla.
error-global-rule-name-required = Pro položky globálního pravidla je nutný název globálního pravidla.
error-global-rule-not-loaded = Globální pravidlo '{ $name }' není načteno.
error-global-rule-id-not-loaded = Globální pravidlo s id '{ $id }' není načteno.
error-global-rule-no-payload = Globální pravidlo '{ $name }' nemá žádný validační obsah.
error-global-rule-id-no-payload = Globální pravidlo s id '{ $id }' nemá žádný validační obsah.
error-no-stored-validation-column = Není vybrán žádný uložený validační sloupec k odstranění.
error-validation-set-unavailable = Validační sada '{ $name }' již není dostupná.
error-global-rule-unavailable = Globální validační pravidlo '{ $name }' již není dostupné.
error-invalid-boolean = Neplatná logická hodnota '{ $value }'. Použijte yes nebo no.
error-must-be-positive-int = { $label } musí být kladné celé číslo.
error-unsupported-char-rule = Nepodporovaný druh znakového pravidla.
error-rule-value-needs-regex = Hodnota pravidla musí obsahovat regulární výraz.
error-rule-value-one-char = Hodnota pravidla musí být přesně jeden znak pro Přesný znak.
error-one-of-one-char = Každá položka Jeden ze znaků musí být přesně jeden znak.
error-rule-value-csv = Hodnota pravidla musí obsahovat znaky oddělené čárkami pro Jeden ze znaků.
error-rule-start-required = Pro Vlastní rozsah je nutný Začátek pravidla.
error-rule-end-required = Pro Vlastní rozsah je nutný Konec pravidla.
error-rule-start-gt-end = Začátek pravidla nemůže být větší než Konec pravidla.
error-min-gt-max = Minimální délka nemůže být větší než Maximální délka.
error-mask-char-one = Znak vstupu masky musí být přesně jeden znak.
error-pending-has-no-column = Čekající validační přiřazení nemá cílový sloupec.
error-column-no-source = Sloupec '{ $column }' nemá vybraný zdroj validace.
error-selected-global-rule-no-payload = Vybrané globální pravidlo '{ $name }' nemá žádný validační obsah.
error-assign-one-column = Přiřaďte validační sadu nebo globální pravidlo alespoň k jednomu sloupci.
error-save-clear-pending = Před odstraněním uložené validace uložte nebo vymažte čekající validační přiřazení.

# --- Validation library status messages (non-fatal hints) -----------------
status-nothing-selected-assignment = V hledání validačního přiřazení není nic vybráno.
status-nothing-selected-set = V hledání knihovny validačních sad není nic vybráno.
status-remove-stored-first = Před přiřazením jiné sady nebo pravidla odstraňte uloženou validaci.
status-select-column-first = Před přiřazením položky validační knihovny vyberte sloupec.
status-no-set-draft-waiting = Žádný návrh validační sady nečeká na toto soukromé pravidlo.

# --- Confirmation / action dialogs ----------------------------------------
dialog-delete-column-title = Smazat sloupec
dialog-discard-new-set-title = Zahodit novou sadu
dialog-discard-new-set-message = Zahodit tento návrh nové sady a vrátit se do knihovny?
dialog-discard-rule-title = Zahodit změny pravidla
dialog-discard-rule-message = Zahodit změny pro tento vybraný typ pravidla a vrátit se k výběru typu pravidla?

# --- Intro page buttons (src/pages/intro) ---------------------------------
intro-btn-continue = Pokračovat
intro-btn-admin = Administrace
intro-btn-login = Přihlášení
intro-btn-register = Registrace

# --- Intro / continue-profile dialogs (src/pages/intro) -------------------
dialog-no-profile-selected-title = Žádný profil není vybrán
dialog-no-profile-selected-message = Nejprve vyberte profil na stránce mimo administraci.
dialog-profile-missing-title = Chybějící profil
dialog-profile-missing-message = Profil '{ $profile }' již není dostupný.
dialog-no-table-title = Žádná tabulka není dostupná
dialog-no-table-message = Profil '{ $profile }' nemá žádné tabulky k otevření.
dialog-continue-failed-title = Pokračování selhalo
dialog-continue-failed-message = Nepodařilo se načíst { $profile }.{ $table }: { $error }

# --- Field labels (used inside composed messages) -------------------------
field-user-id = ID uživatele
field-username = Uživatelské jméno
field-email = E-mail
field-role = Role
field-rule-start = Začátek pravidla
field-rule-end = Konec pravidla
field-min-length = Minimální délka
field-max-length = Maximální délka
register-success-heading = Registrace úspěšná!
login-success-heading = Přihlášení úspěšné!
