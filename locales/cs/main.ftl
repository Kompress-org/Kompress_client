# ============================================================================
# Czech (cs) locale. Keys must stay identical to locales/en/main.ftl.
# Only the values (right of "=") are translated. See translations.md.
# ============================================================================

# --- Common / shared (buttons, generic words used on many pages) ----------
common-ok = OK
common-cancel = Zrušit
common-close = Zavřít
common-yes = Ano
common-no = Ne
common-save = Uložit
common-create-new = Vytvořit nový
common-edit = Upravit
common-back = Zpět
common-submit = Odeslat
common-confirm = Potvrdit
common-delete = Smazat
common-remove = Odebrat
common-unknown = Neznámé
common-return = Návrat
common-force-close = Vynutit zavření
common-logout = Odhlásit se

# --- Login page (src/pages/login) -----------------------------------------
login-title = Přihlášení
login-button-login = Přihlásit se
login-button-return = Zpět
login-button-register = Registrovat se
login-server-status = Server: { $endpoint } · připojeno

# --- Register page (src/pages/register) -----------------------------------
register-title = Registrace
register-button-register = Registrovat se
register-button-return = Zpět
register-optional-fields-hint = * jsou volitelná pole

# --- Change password page (src/pages/change_password) ----------------------
password-title = Změna hesla
password-reset-title = Obnovení hesla uživatele
password-button-change = Změnit heslo
password-button-reset = Obnovit heslo
password-button-return = Zpět
password-empty-current-hint = U čerstvě vytvořeného účtu nechte aktuální heslo prázdné.
password-reset-hint = Zadejte uživatelské jméno účtu s nižší rolí a jeho nové heslo.
dialog-password-success-title = Heslo změněno
dialog-password-reset-success-title = Heslo obnoveno
dialog-password-failed-title = Změna hesla selhala
dialog-password-reset-failed-title = Obnovení hesla selhalo
dialog-password-error-title = Chyba hesla
password-changed-message = Vaše nové heslo je aktivní.
password-reset-message = Nové heslo uživatele je aktivní.
field-current-password = Aktuální heslo
field-new-password = Nové heslo
field-confirm-new-password = Potvrdit nové heslo
error-new-password-empty = Nové heslo je povinné
error-password-mismatch = Nová hesla se neshodují
error-reset-username-empty = Uživatelské jméno je povinné
error-not-authenticated = Nejste přihlášeni. Přihlaste se znovu.
error-auth-client-creation = Nepodařilo se připojit k ověřovací službě.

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
picker-order-by = Seřadit podle
picker-select-order = Vyberte sloupec a směr řazení.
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
common-print = Tisk
button-export-head = Exportovat hlavičku

# --- Print page (src/pages/print) -----------------------------------------
print-title = Tisk
print-templates-title = Šablony
print-targets-title = Cílový JSON
print-sources-title = Zdroje
print-selection-title = Výběr
print-no-templates = Nebyly nalezeny žádné tiskové šablony.
print-no-targets = Tato šablona nedeklaruje žádná vstupní pole.
print-no-form-context = Otevřete tuto stránku příkazem :print z formuláře pro mapování dat aktuálního řádku.
print-select-source-hint = Vyberte zdroj pro namapování tohoto cíle.

# --- Save / Import / Export result dialogs (async_results, *_logic) --------
dialog-save-success-title = Uložení úspěšné
dialog-save-failed-title = Uložení selhalo
dialog-row-stale-title = Řádek se změnil na serveru
dialog-row-id-conflict-title = ID řádku je již obsazené
dialog-row-id-conflict-message = Vytvořit tato data jako nový řádek s nově přiděleným ID?
dialog-save-error-title = Chyba uložení
dialog-server-error-title = Požadavek na server selhal
dialog-computed-refresh-failed-title = Vypočítaná hodnota není dostupná
dialog-import-success-title = Import úspěšný
dialog-import-failed-title = Import selhal
dialog-import-blocked-title = Import zablokován
dialog-export-success-title = Export úspěšný
dialog-export-failed-title = Export selhal

# --- Status-bar messages (interaction.command_message) --------------------
status-save-failed = Uložení selhalo: { $error }
status-save-cancelled = Ukládání zrušeno
status-computed-refresh-failed = Vypočítaná hodnota není dostupná: { $error }
status-import-failed = Import selhal: { $error }
status-export-failed = Export selhal: { $error }
status-cannot-close-only-pane = Nelze zavřít jediný panel
status-splits-form-buffers-only = Rozdělení je momentálně dostupné pouze pro formulářové buffery
status-split-editor-failed = Nepodařilo se vytvořit samostatný editor pro rozdělený panel
status-current-row-has-no-preview = Aktuální řádek nemá náhled typu { $kind }.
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
dialog-close-unsaved-buffer-title = Neuložené změny
dialog-close-unsaved-buffer-message = Zahodit neuložené změny a zavřít tento buffer?

# --- Intro page buttons (src/pages/intro) ---------------------------------
intro-forms-title = Formuláře
intro-workspace = Pracovní prostor: { $profile }
intro-theme = Motiv: { $name }
intro-table-number-hint = Zadejte číslo tabulky a stiskněte Enter
intro-table-number-invalid = Tabulka s číslem { $number } není dostupná.
intro-btn-continue = Otevřít formuláře
intro-btn-admin = Administrace
intro-btn-auth = Autentizace
intro-btn-login = Přihlášení
intro-btn-register = Registrace
intro-btn-document-archive = Dokumenty
intro-btn-keybindings = Klávesové zkratky
auth-title = Autentizace

# --- Intro / continue-profile dialogs (src/pages/intro) -------------------
dialog-no-profile-selected-title = Žádný profil není vybrán
dialog-no-profile-selected-message = Nejprve vyberte profil na stránce mimo administraci.
dialog-profile-missing-title = Chybějící profil
dialog-profile-missing-message = Profil '{ $profile }' již není dostupný.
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
field-export-path = Cesta exportu
field-filename = Název souboru
field-target-profile = Cílový profil
field-target-table = Cílová tabulka
field-csv-path = Cesta CSV
field-set-name = Název sady
field-description = Popis
field-display-equation = Zobrazená rovnice
field-global-rule-name = Název globálního pravidla
field-item-name = Název položky
field-item-description = Popis položky
field-logic-name = Název logiky
field-preset = Předvolba
field-required = Povinné
field-count-mode = Režim počítání
field-character-rule = Znakové pravidlo
field-rule-scope = Rozsah pravidla
field-rule-value = Hodnota pravidla
field-allowed-values = Povolené hodnoty
field-allow-empty = Povolit prázdné
field-case-insensitive = Nerozlišovat velikost písmen
field-mask-pattern = Vzor masky
field-mask-input-char = Znak masky
field-mask-storage = Uložená maska
field-external-validation = Externí validace
validation-suggest-mask-storage-raw = Pouze vstup uživatele
validation-suggest-mask-storage-formatted = Vstup uživatele se znaky masky
error-mask-storage-mode = Ukládání masky musí být raw nebo formatted
field-rule-name = Název pravidla
field-email-optional = E-mail (volitelné)
field-password-optional = Heslo (volitelné)
field-confirm-password = Potvrdit heslo
field-role-optional = Role (volitelné)
field-timezone = Časové pásmo
field-phone-country = Země telefonního čísla (ISO kód)
register-success-heading = Registrace úspěšná!
login-success-heading = Přihlášení úspěšné!

# ============================================================================
# Additions (Czech) — mirror of en additions.
# ============================================================================

# --- Admin selection dialogs ----------------------------------------------
dialog-no-table-selected-title = Není vybrána tabulka
dialog-no-column-selected-title = Není vybrán sloupec
admin-select-profile-import-export = Nejprve vyberte profil pro import nebo export dat.
admin-select-table-import-export = Nejprve vyberte tabulku pro import nebo export dat.
admin-select-table-for-column = Nejprve vyberte tabulku pro výběr sloupce.
admin-select-profile-for-table = Nejprve vyberte profil pro výběr tabulky.
admin-select-profile-add-logic = Nejprve vyberte profil pro přidání logiky.
admin-select-table-add-logic = Nejprve vyberte tabulku pro přidání logiky.
admin-table-unavailable = Vybraná tabulka již není dostupná.
admin-select-column-add-logic = Nejprve vyberte sloupec pro přidání logiky.
admin-column-unavailable = Vybraný sloupec již není dostupný.
admin-select-profile-add-validation = Nejprve vyberte profil pro přidání validace.
admin-select-table-add-validation = Nejprve vyberte tabulku pro přidání validace.

# --- Save / Remove error dialogs ------------------------------------------
dialog-remove-error-title = Chyba odstranění
dialog-assignment-removed-title = Přiřazení odstraněno
dialog-assignment-removed-message = Čekající přiřazení validace bylo odstraněno z vybraného sloupce.
error-cannot-save-no-target-table = Nelze uložit: není vybrána cílová tabulka
error-cannot-save-logic-name-empty = Nelze uložit: název logiky je prázdný
error-cannot-save-target-column = Nelze uložit: není vybrán cílový sloupec
error-cannot-save-script-empty = Nelze uložit: obsah skriptu je prázdný
error-cannot-remove-no-target-table = Nelze odstranit: není vybrána cílová tabulka
error-no-stored-validation-to-remove = Vybraný sloupec nemá uloženou validaci k odstranění.
error-save-cancel-pending-before-remove = Před odstraněním uložené validace uložte nebo zrušte čekající přiřazení.
error-cannot-save-table-name-empty = Nelze uložit: název tabulky je prázdný
error-cannot-save-no-columns = Nelze uložit: nejsou definovány žádné sloupce

# --- Command / status messages --------------------------------------------
status-login-dialog-closed = Přihlašovací okno zavřeno
status-logged-out = Úspěšně odhlášen
status-import-completed = Import dokončen.
status-deletion-cancelled = Odstranění zrušeno.
status-select-profile-retry = Vyberte profil a zkuste to znovu.
status-rule-changes-kept = Změny pravidla zachovány.
status-new-set-draft-kept = Koncept nové sady zachován.
status-dialog-closed = Okno zavřeno.
status-input-updated = Vstup aktualizován.
status-no-changes = Žádné změny k uložení.
status-entry-updated = Záznam aktualizován.
status-entry-created = Nový záznam vytvořen.
status-saved-waiting = { $count ->
    [one] Uloženo. { $count } částka čeká na směnný kurz. Zobrazte ji příkazem { $command }
    [few] Uloženo. { $count } částky čekají na směnný kurz. Zobrazte je příkazem { $command }
   *[other] Uloženo. { $count } částek čeká na směnný kurz. Zobrazte je příkazem { $command }
}
status-goto-definition-row = Otevřeno { $table }, záznam { $id }.
status-goto-definition-new = Otevřen nový záznam v { $table }.
status-goto-definition-unavailable = Toto pole neodkazuje na jinou tabulku.

# --- Logic references picker ----------------------------------------------
picker-logic-refs-title = odkazy logiky
picker-logic-refs-placeholder = hledejte sloupce nebo použijte %table, %column, %kind
picker-no-logic-refs-match = Tomuto dotazu neodpovídají žádné odkazy skriptu.
object-type-kind = Druh
object-type-target = Cíl
picker-target-column = Cílový sloupec { $column }

# --- Add logic preview pane -----------------------------------------------
add-logic-script-preview = Náhled skriptu
add-logic-press-enter-pane = Stisknutím Enter otevřete panel skriptu
add-logic-insert-mode-hint = Uvnitř panelu použijte i/a pro vstup do režimu vkládání

# --- Validation set buttons & preview panes -------------------------------
validation-set-btn-new-set = Nová sada
validation-set-btn-save-set = Uložit sadu
validation-set-btn-unselect = Zrušit výběr
validation-set-btn-private-rule = Soukromé pravidlo
validation-set-btn-global-rule = Globální pravidlo
validation-set-rule-preview-title = Náhled pravidla
validation-set-set-preview-title = Náhled sady
validation-set-scope-global-rule = Globální pravidlo
validation-set-scope-validation-set = Validační sada
validation-set-kind-set = Validační sada
validation-set-kind-global-rule = Globální pravidlo
validation-set-no-description = Bez popisu
validation-set-rule-count = { $count ->
    [one] { $count } pravidlo
    [few] { $count } pravidla
   *[other] { $count } pravidel
}
validation-set-preview-pane = Náhled
validation-set-no-rule-selected = Není vybráno žádné pravidlo.
validation-set-no-rules-preview = Žádná pravidla k náhledu.
validation-set-preview-unavailable = Náhled nedostupný: { $error }
validation-set-set-rules-pane = Pravidla sady
validation-set-global-rules-pane = Globální pravidla
validation-set-library-pane = Knihovna
validation-set-no-private-global-loaded = Nejsou načtena žádná soukromá ani globální pravidla.
validation-set-no-sets-or-rules-loaded = Nejsou načteny žádné sady ani globální pravidla.
validation-set-select-library-preview = Vyberte sadu nebo globální pravidlo v Knihovně pro náhled.

# --- Add table UI headers & empty states ----------------------------------
table-header-index = Index
table-header-name = Název
table-header-type = Typ
table-header-mode = Režim
table-header-table = Tabulka
table-header-sel = Výběr
table-header-column = Sloupec
table-header-option = Možnost
table-header-created-by = Vytvořil
table-no-columns = Žádné sloupce
table-no-existing-tables = Žádné existující tabulky
table-no-user-columns = Žádné uživatelské sloupce

# --- Add table field labels & inline validation ---------------------------
field-profile-name = Název profilu
field-table-name = Název tabulky
field-column-name = Název sloupce
error-table-name-conflict = Tabulka s názvem '{ $table }' již existuje v profilu '{ $profile }'. Zvolte jiný název tabulky.
error-add-column-first = Před pokračováním přidejte alespoň jeden sloupec
error-column-prefixed = Sloupec '{ $column }': { $error }
error-both-name-type-required = Vyžaduje se název i typ sloupce
error-column-name-exists = Název sloupce již existuje
error-no-columns-marked = Žádné sloupce nejsou označeny. Označte sloupce pomocí [*] pro jejich odstranění.
status-column-added = Sloupec '{ $column }' úspěšně přidán
status-columns-deleted = { $count ->
    [one] Odstraněn { $count } sloupec
    [few] Odstraněny { $count } sloupce
   *[other] Odstraněno { $count } sloupců
}
error-profile-name-reserved = Název profilu je rezervovaný a nelze jej použít
error-identifier-empty = { $label } nemůže být prázdný
error-identifier-whitespace = { $label } nemůže mít mezery na začátku ani na konci
error-identifier-underscore = { $label } nemůže začínat podtržítkem
error-identifier-number = { $label } nemůže začínat číslem
error-identifier-too-long = { $label } překračuje limit 63 znaků
error-identifier-charset = { $label } může obsahovat pouze malá písmena, čísla a podtržítka
error-identifier-reserved-table = { $label } nemůže být 'id', 'deleted', 'created_at', 'row_revision' ani končit na '_id'
error-invalid-field-type = Neplatný typ pole: { $type }
error-precision-min = Precision musí být >= 1
error-scale-gt-precision = Scale nemůže být > precision
error-decimal-arg-signs = { $label } nemůže mít explicitní znaménka plus/mínus
error-decimal-arg-whole = { $label } musí být celé číslo
error-decimal-arg-leading-zeros = { $label } nemůže mít úvodní nuly
error-decimal-arg-invalid-chars = { $label } obsahuje neplatné znaky
error-decimal-arg-invalid = Neplatný { $label }

# --- Export / CSV parse errors --------------------------------------------
error-export-path-missing = Cesta exportu '{ $path }' neexistuje
error-csv-unterminated-quote = Záznam CSV má neukončené pole v uvozovkách

# ============================================================================
# Round 2 additions (Czech).
# ============================================================================

dialog-stored-validation-title = Uložená validace
import-csv-headers-row = Hlavičky CSV importu
import-progress-status = Stav:
import-progress-rows = Připravené řádky:
import-progress-inserted = Zapsané řádky:
import-progress-last-id = Poslední zdrojové id:
import-progress-last-error = Poslední chyba:
status-closed-returned-intro = Zavřeno '{ $name }' - návrat na Úvod
status-closed-buffer = Zavřeno '{ $name }'
status-buffer-close-failed = Buffer '{ $name }' se nepodařilo zavřít

rp-empty = Prázdné
rp-at-min = Na minimu
rp-too-short = Příliš krátké
rp-above-min = Nad minimem
rp-at-max = Na maximu
rp-too-long = Příliš dlouhé
rp-allowed = Povoleno
rp-other = Jiné
rp-mask = Maska
rp-fits = Vyhovuje
rp-short = Krátké
rp-overflow = Přeplněno
rp-check = Kontrola
rp-result = Výsledek
rp-unavailable = Nedostupné
rp-rejected = Zamítnuto
rp-pass = Projde
rp-fail = Selže
rp-blocked-required = blokováno: povinné
rp-passes = projde
rp-fails-below = selže pod { $limit }{ $unit }
rp-fails-above = selže nad { $limit }{ $unit }
rp-blocked-not-allowed = blokováno: nepovoleno
rp-blocked = blokováno
rp-slot = pozice '{ $char }'
rp-incomplete-display = neúplné zobrazení
rp-extra-input-ignored = nadbytečný vstup ignorován
rp-pending-external = čeká na externí kontrolu
rp-external-disabled = externí kontrola vypnuta
rp-updates-field = aktualizuje stav pole
rp-stays-pending = zůstává čekající
rp-all-digits = samé číslice
rp-a-blocked = A je blokováno
rp-letters-only = pouze písmena
rp-7-blocked = 7 je blokováno
rp-letters-digits = písmena a číslice
rp-dash-blocked = - je blokováno
rp-exact-match = přesná shoda
rp-needs = potřebuje { $char }
rp-listed-value = uvedená hodnota
rp-not-listed = neuvedeno
rp-matches = odpovídá { $pattern }
rp-outside-pattern = mimo vzor
rp-outside-rule = mimo pravidlo
rp-checked-at = kontrolováno na { $scope }

# ============================================================================
# Round 3 additions (Czech).
# ============================================================================
common-na = N/A
admin-all-profiles = Všechny profily
admin-select-table-first = Nejprve vyberte tabulku.
admin-no-user-columns = Žádné dostupné uživatelské sloupce.
admin-no-profile-structure = Struktura profilu není dostupná.
admin-tables-heading = Tabulky
admin-no-tables = Žádné dostupné tabulky.
admin-depends-none = závisí na: žádné
admin-depends-on = závisí na: { $deps }
admin-press-enter-profile = Stisknutím Enter vyberte nebo zrušte výběr tohoto profilu.
admin-profile-label = Profil:
status-picker-data-failed = Nepodařilo se připravit data výběru: { $error }

status-nothing-reverted = Nic se nevrátilo.
status-unsaved-changes = Neuložené změny. Před navigací uložte (Ctrl+S) nebo vraťte (Ctrl+R).
error-validation-char-constraint = Validace selhala pro sloupec '{ $column }': znak '{ $char }' na pozici { $position } nesplňuje nastavené omezení

picker-current-table-title = { $table } řádků
picker-profile-rows-title = { $profile } řádků profilu
picker-loading-latest-rows = Načítají se nejnovější řádky...
picker-type-to-search = Pište pro hledání v tomto profilu.
picker-no-reference-targets = Tomuto dotazu neodpovídají žádné cílové odkazy.
picker-no-target-columns = Tomuto dotazu neodpovídají žádné cílové sloupce.
picker-search-failed = Hledání selhalo: { $error }
picker-search-failed2 = Hledání ve výběru selhalo: { $error }

common-unnamed = (bez názvu)
validation-set-no-description-inline = bez popisu
validation-set-private-tag = [SOUKROMÉ]

add-logic-script-hint = Skript  @column  @table.column

cmdline-incomplete = [Neúplné]
cmdline-unknown = [Neznámé: { $cmd }]
cmdline-invalid-path = [Neplatný formát cesty]
cmdline-load-error = [Chyba načtení: { $error }]

status-preview-failed = Náhled selhal: { $error }
status-export-head-failed = Export hlavičky selhal: { $error }
error-export-head-dir = Nepodařilo se vytvořit adresář hlavičky exportu '{ $path }'
error-export-head-file = Nepodařilo se vytvořit soubor hlavičky exportu '{ $path }'

status-load-columns-failed = Nepodařilo se načíst sloupce pro '{ $table }': { $error }
status-row-search-failed = Hledání řádků selhalo: { $error }

validation-suggest-characters = Znaky
validation-suggest-bytes = Bajty
validation-suggest-display-width = Zobrazená šířka
validation-suggest-custom = Vlastní
validation-suggest-required-text = Povinný text
validation-suggest-exact-10 = Přesně 10 číslic
validation-suggest-phone = Telefonní číslo (10 číslic)
validation-suggest-enum-list = Seznam povolených hodnot
validation-suggest-none = Žádné
validation-suggest-alphabetic = Abecední
validation-suggest-numeric = Číselné
validation-suggest-alphanumeric = Alfanumerické
validation-suggest-exact-char = Přesný znak
validation-suggest-one-of = Jeden ze znaků
validation-suggest-regex = Regulární výraz
validation-suggest-all-chars = Všechny znaky
validation-suggest-first-char = První znak
validation-suggest-custom-range = Vlastní rozsah

validation-source-set = SADA { $name }
validation-source-rule = PRAVIDLO { $name }
validation-stored-label = uložená validace
validation-no-columns-table = Pro tuto tabulku nebyly nalezeny žádné sloupce.
validation-loaded-no-validations = Načteno { $columns } sloupců. Pro tuto tabulku nejsou uloženy žádné validace.
validation-loaded-simplified = Načteno { $columns } sloupců a { $validations } validací. Některá pokročilá pravidla byla zjednodušena pro '{ $column }'.
validation-loaded = Načteno { $columns } sloupců a { $validations } validací.
validation-invalid-count-mode = Neplatný režim počítání '{ $mode }'. Použijte chars, bytes nebo display_width.
validation-multiple-patterns-warning = Načtená validace má více pravidel vzoru; editor zobrazuje pouze první.
validation-remove-failed = Nepodařilo se odstranit validaci pro sloupec '{ $column }': { $error }
validation-removed-stored = Uložená validace pro sloupec '{ $column }' byla odstraněna.
validation-select-set-or-rule = Vyberte sadu nebo globální pravidlo.
validation-table-id = ID { $id }
validation-not-selected = Nevybráno
validation-no-pending = Žádné čekající přiřazení
validation-header-profile = Profil: { $profile }
validation-header-table = Tabulka: { $table }
validation-header-column = Sloupec: { $column }  Přiřazení: { $assignment }

validation-rule-btn-save-inline = Uložit inline
validation-rule-btn-save-global = Uložit globálně
validation-rule-title-private = Přidat pravidlo - soukromé pro sadu
validation-rule-title-global = Přidat pravidlo - globální
validation-rule-global = globální
validation-rule-header-profile = Profil: { $profile }
validation-rule-header-target = Cíl: { $target }
validation-rule-target-private = inline/soukromé pravidlo sady nebo globální opakovatelné pravidlo
validation-rule-target-global = globální opakovatelné pravidlo
validation-rule-saved = Validační pravidlo '{ $name }' uloženo.
validation-rule-save-failed = Validační pravidlo '{ $name }' se nepodařilo uložit.

validation-set-duplicate-rule = Validační sada obsahuje duplicitní pravidlo '{ $name }'.
validation-set-duplicate-rule-id = Validační sada obsahuje duplicitní id pravidla '{ $id }'.

forms-fx-title = Pravidla měnového přecenění
forms-fx-account = Účet v cizí měně
forms-fx-mode = Režim přecenění
forms-fx-reason = Důvod neuplatnění přecenění
forms-fx-adjustment = Účet oceňovacího rozdílu
forms-fx-gain = Účet kurzových zisků
forms-fx-loss = Účet kurzových ztrát
forms-fx-policy = Pravidlo směnného kurzu
forms-fx-source = Poskytovatel kurzu (volitelné)
forms-fx-period = Přecenit při
forms-fx-mode-manual = Ručně — úpravy zaúčtuji sám
forms-fx-mode-automatic = Automaticky — vytvořit úpravy při uzavření
forms-fx-mode-not-applicable = Neuplatňuje se — vyžaduje se důvod
forms-fx-policy-official = Oficiálně zveřejněné kurzy
forms-fx-policy-custom = Uložené vlastní kurzy
forms-fx-period-year = Roční uzávěrce
forms-fx-period-every = Uzavření každého období
forms-fx-currency-help = Vyberte měnu účtu. Pro účet v cizí měně přidejte před uzavřením nastavení do fx_rules.
forms-fx-account-help = Vyberte účet v cizí měně pomocí návrhů. Propojený záznam otevřete přechodem na definici. Uložené pravidlo nelze přesunout na jiný účet.
forms-fx-adjustment-help = Jen automaticky: vyberte samostatný účet v měně účetnictví pro oceňovací rozdíly tohoto účtu.
forms-fx-destination-help = Jen automaticky: vyberte účtovací účet v měně účetnictví. Účty rozdílu, zisku a ztráty musí být odlišné.
forms-fx-reason-help = Režim Neuplatňuje se vyžaduje důvod, proč tento účet nepotřebuje přecenění.
forms-fx-policy-help = Jen automaticky: pomocí návrhů vyberte oficiálně zveřejněné nebo uložené vlastní kurzy.
forms-fx-source-help = Volitelný identifikátor poskytovatele. Prázdné pole použije nastaveného poskytovatele. Při ostatních režimech pole vymažte.
forms-fx-period-help = Jen automaticky: roční uzávěrka nebo každé období. Prázdné znamená roční uzávěrku. Při ostatních režimech pole vymažte.
forms-fx-manual-help = Ručně: úpravy vypočítáte a zaúčtujete sami. Uzavření nekontroluje jejich zaúčtování. Vymažte automatická nastavení.
forms-fx-automatic-help = Automaticky: uzavření zobrazí a zaúčtuje úpravy; opětovné otevření je stornuje. Vyberte tři cílové účty a pravidlo kurzu.
forms-fx-not-applicable-help = Neuplatňuje se: bez automatické úpravy. Zadejte důvod a vymažte automatická nastavení.
forms-fx-unconfigured-help = Pomocí návrhů vyberte Ručně, Automaticky nebo Neuplatňuje se. Chybějící nastavení blokuje uzavření.
forms-fx-select-account = Z návrhů vyberte účet v cizí měně.
forms-fx-reason-required = Zadejte důvod pro režim Neuplatňuje se.
forms-fx-mode-required = Vyberte Ručně, Automaticky nebo Neuplatňuje se.
forms-fx-destinations-required = Automatické přecenění vyžaduje účet rozdílu, zisku a ztráty. Každý vyberte pomocí návrhů.
forms-fx-destinations-distinct = Účty rozdílu, zisku a ztráty musí být odlišné.
forms-fx-policy-required = Vyberte oficiálně zveřejněné nebo uložené vlastní kurzy.
forms-fx-period-invalid = Vyberte roční uzávěrku nebo uzavření každého období.
forms-fx-clear-automatic = Před použitím režimu Ručně nebo Neuplatňuje se vymažte účty rozdílu, zisku, ztráty, pravidlo kurzu, poskytovatele a období.

# Keybindings page
keybindings-page-title-preset = Klávesové zkratky · { $preset }
keybindings-page-invalid-group = Neplatná konfigurace
keybindings-page-invalid-entry = Neplatná položka
keybindings-page-invalid-error = { $error }
keybindings-page-invalid-status = ⚠ neplatné
keybindings-page-conflict = ⚠ konflikt
keybindings-page-shadowed = zastíněno
keybindings-page-line = řádek { $line }
keybindings-page-source-default = výchozí
keybindings-page-source-config = konfigurace
keybindings-page-count = { $shown } z { $total }
keybindings-page-problem-count = ⚠ Problémy: { $count }
keybindings-page-search-hint = { $key } hledat
keybindings-page-query = / { $query }
keybindings-page-empty = Nic neodpovídá.
keybindings-page-help-search = hledat
keybindings-page-help-problems = problémy
keybindings-page-help-config = moje konfigurace
keybindings-page-help-mode = režim
keybindings-page-help-clear = vymazat
keybindings-page-help-press = stisk klávesy
keybindings-page-help-fold = sbalit
keybindings-page-help-back = zpět
keybindings-page-search-help = Pište pro hledání · ↑/↓ pohyb · Enter seznam · Esc vymazat hledání
keybindings-page-press-help = Stiskněte klávesy pro vyhledání · Esc ukončí (Esc nelze vyhledat)
keybindings-page-lookup = Klávesa: { $keys }
keybindings-page-lookup-row = { $mode }  { $action }  { $keys }  { $source } { $prefix }
keybindings-page-prefix = (začíná touto klávesou)
keybindings-page-location = [{ $section }] řádek { $line }
keybindings-page-also = Také přiřazeno k { $action }: { $location }.
keybindings-page-also-default = Ve výchozím nastavení také přiřazeno k { $action }.
keybindings-page-also-config = Ve vaší konfiguraci také přiřazeno k { $action }.
keybindings-page-default-was = Výchozí zkratka byla { $keys }.
keybindings-page-fix-conflict = Oprava: odstraňte jednu z konfliktních zkratek a restartujte klienta.
keybindings-page-fix-invalid = Oprava: opravte položku konfigurace a restartujte klienta.
keybindings-page-restart = Po změně konfigurace restartujte klienta.
keybindings-page-suggestion = Mysleli jste { $action }?
keybindings-page-macro = Makro akcí
keybindings-page-shadow = { $first } v { $winner } zastíní { $shadowed } v { $mode }.
keybindings-page-overlap = V { $mode } sdílí { $first } a akce editoru { $second } tuto klávesu. Směrování: { $routing }.
keybindings-page-override = V { $mode } vaše konfigurace nahrazuje { $default } za { $user }.
keybindings-page-keymap-first = nejprve zkratka aplikace
keybindings-page-canvas-first = nejprve zkratka editoru
keybindings-page-sticky-first = nejprve aktivní sekvence editoru

posting-template-select = Vyberte předkontaci
posting-template-none = V tomto profilu nejsou aktivní předkontace
posting-template-search = Hledat
posting-template-document = Číslo dokladu
posting-template-date = Datum zdanitelného plnění
posting-template-preview = Náhled
posting-template-post = Zaúčtovat řádky
posting-template-account = Účet
posting-template-side = Strana
posting-template-amount = Částka
posting-template-values = Další hodnoty
posting-template-debit = Má dáti
posting-template-credit = Dal
posting-template-rows = Řádky
posting-template-totals = Součty
posting-template-invalid-kind = Neplatný druh vstupu předkontace
posting-template-invalid-side = Neplatná strana účtování
posting-template-document-required = Zadejte číslo dokladu
posting-template-invalid-date = Zadejte platné datum (YYYY-MM-DD)
posting-template-required = Povinná hodnota
posting-template-invalid-record = Zadejte kladné ID řádku
posting-template-missing-money = Chybí peněžní hodnota
posting-template-no-picker = bez výběru
posting-template-table-missing = Propojená tabulka nebyla nalezena
posting-template-closed = Vraťte se na stránku předkontace
posting-template-save-again = Náhled je připraven. Opětovným uložením zaúčtujete řádky.
posting-template-stale = Náhled je neaktuální. Uložením jej obnovíte.
posting-template-missing-preview = Náhled chybí. Uložením zobrazíte řádky.
posting-template-posted = Zaúčtováno { $rows } řádků do tabulky { $table }.
posting-template-discard-title = Zahodit rozpracovanou předkontaci?
posting-template-discard-message = Tento účetní formulář obsahuje neuložené změny.
posting-template-keep-editing = Pokračovat v úpravách
posting-template-discard = Zahodit

intro-btn-posting-templates = Předkontace
posting-template-select-profile = Vyberte profil pro otevření předkontací.

conversion-required = Povinný
conversion-convert = Převést
conversion-target = Cílová měna
conversion-name = Název vytvořeného sloupce (volitelný)
conversion-date = Datum ze sloupce
conversion-group = Sloupec kurzu
conversion-rate-definition = Směnný kurz
conversion-rate-in-use = Tento kurz používá peněžní sloupec. Nejdříve odstraňte příslušný přepočet.
journal-short-debit = Na straně Má dáti chybí { $amount }
journal-short-credit = Na straně Dal chybí { $amount }
journal-invalid-balance = Neplatný zůstatek deníku
formula-new-records = Nové vzorce platí jen pro nové záznamy.
record-change-review = Zkontrolovat změny záznamů
record-change-inputs = Změněné vstupy
record-change-revert = Vrátit { $field }
record-change-manual = Pokud chcete vybrat vlastní kurz, zrušte tuto kontrolu a změňte režim kurzu v rozepsaném záznamu.
record-change-more = { $count ->
    [one] a další { $count } záznam, který změněnou hodnotu pouze čte.
    [few] a další { $count } záznamy, které změněnou hodnotu pouze čtou.
   *[other] a dalších { $count } záznamů, které změněnou hodnotu pouze čtou.
}
record-state-waiting = Čeká se
record-state-invalid = Neplatná hodnota
record-changed = Záznam se změnil. Znovu ho načtěte.
record-reload-required = Uloženo. Pro zobrazení aktuálních hodnot znovu načtěte záznam.
conversion-refresh-help = Na upravitelném záznamu s vlastním kurzem použijte :exchange-rates refresh <sloupec kurzu>.
conversion-rate-changed = Kurz k datu { $date }: použili jste { $used }, nyní je { $current }.
conversion-rate-changed-review = Zkontrolujte změnu příkazem :exchange-rates refresh { $column }
conversion-rate-changed-kept = Částky v tomto záznamu zůstávají beze změny.
conversion-group-mismatch = Pro společný kurz použijte stejné měny a stejný sloupec data.
conversion-owner-link = Odkaz na vlastníka
conversion-posting-link = Zaúčtovat přepočtenou částku přes
conversion-posting-target = Sloupec přepočtené částky
conversion-owner-required = Pro převzetí kurzu vyberte odkaz na vlastníka.
conversion-group-inherited = Kurz od vlastníka
conversion-date-required = Nejprve přidejte povinný sloupec DATE; převod jej vyžaduje.
conversion-date-in-use = Tento sloupec s datem se používá pro převod.
conversion-read-only = Pouze pro čtení
conversion-amount = Přepočtená částka
conversion-proof = Doklad o převodu
posting-link = Zapisovat přes propojení
posting-target = Zapisovat do sloupce
posting-date = Datum zápisu z
posting-link-missing = Vyberte propojovací sloupec této tabulky, přes který se bude zapisovat.
posting-target-missing = Zadejte sloupec knihy, do kterého se bude zapisovat.
posting-date-required = Textový zápis potřebuje povinný sloupec DATE s datem.
link-mode-invalid = Režim odkazu musí být LOOKUP nebo COPIED.
linked-value-mode-needs-copied = Odkaz { $link } je COPIED, proto hodnoty čtené přes něj musí být také COPIED.
posting-column-in-use = Tento sloupec používá zápis do knihy.

conversion-nothing-used = Kurz nebyl použit

conversion-info-converts-to = Přepočte se na
conversion-info-accounting-currency = Účetní měna
conversion-info-date-from = Datum z
conversion-info-status = Stav
conversion-info-waiting = Čeká se na částku, měnu nebo datum
conversion-info-nothing = Není co přepočítat (už { $currency })
conversion-info-will-convert = Přepočte se
conversion-info-details = Podrobnosti
conversion-info-unavailable = Nedostupné
conversion-info-original = Původní částka
conversion-info-converted = Přepočtená částka
conversion-info-rate = Kurz
conversion-info-source = Zdroj
conversion-info-method = Metoda
conversion-info-basis-date = Rozhodné datum
conversion-info-rate-date = Datum kurzu
conversion-info-reason = Důvod
conversion-info-by = Vybral
conversion-info-at = Čas
conversion-info-proof = Doklad
conversion-info-next = Dále
rate-menu-title = Měnové kurzy: { $profile }
rate-menu-default = výchozí { $source }

rate-command-description = Zobrazit kurzy profilu nebo přidat měnu a zdroj
rate-command-inspect = Zobrazit nastavení měnových kurzů
rate-source-ready = Připraveno
rate-source-pending = Čeká na doplnění
rate-command-shown = Nastavení měnových kurzů je v datovém menu
rate-command-added = Přidáno { $currency }/{ $source } do { $profile } (výchozí zdroj: { $default })
rate-command-usage = Použití: exchange-rates PROFILE [FOREIGN_CURRENCY SOURCE [default]]
rate-command-failed = Nastavení měnových kurzů selhalo: { $error }
rate-menu-enabled-sources = Povolené zdroje
rate-waiting = Čeká na kurz
rate-waiting-next = Změňte režim kurzu v řádku nebo řádek znovu uložte

healthcheck-title = Řádky čekající na kurz
healthcheck-description = Najít řádky čekající na směnný kurz
healthcheck-ready = Vše má kurz
healthcheck-cut-off = Řádky čekající na kurz — seznam je zkrácený
healthcheck-search = Hledat čekající řádky
healthcheck-table = Tabulka
healthcheck-record = Záznam
healthcheck-column = Sloupec částky
healthcheck-amount = Částka
healthcheck-target = Cílová měna
healthcheck-date = Datum
healthcheck-publication = Čeká na zveřejnění
healthcheck-coverage = Čeká na synchronizaci
healthcheck-unsupported = Nepodporovaná měna
healthcheck-custom = Chybí vlastní kurz
healthcheck-owner = Vyberte kurz v nadřazeném záznamu
healthcheck-accept = Připraveno k potvrzení
healthcheck-invalid = Neznámý stav přepočtu
healthcheck-usage = Použití: healthcheck [profil]; nejprve vyberte profil
healthcheck-failed = Kontrola selhala: { $error }
rate-preview-review = Před uložením zkontrolujte náhled kurzu.

import-failure-error = chyba
import-failure-file = soubor
import-failure-database = databáze
import-failure-help = nápověda
import-failure-script = skript
import-failure-inputs = vstupy
import-failure-from = zdroj
import-failure-row-shown = { $table }:{ $id } zobrazené jako „{ $label }“
import-failure-row-plain = { $table }:{ $id }
import-failure-aggregate = { $operation }({ $table }.{ $column }) přes { $count } řádků = { $value }
import-failure-row = řádek
import-failure-column = sloupec
import-failure-empty = (prázdné)

column-required-by = potřebné pro { $columns }

add-logic-enforcement-strict = Přísný výpočet
add-logic-enforcement-overridable = Přepisovatelný výpočet
forms-stale-manual = ručně
forms-stale-automatic = automaticky
forms-script-override = Přepsáno { $actual } · Očekáváno { $expected } · :reset_calculated
forms-copied-override = Přepsáno { $actual } · Zkopírováno { $expected } · :reset_calculated

rate-mode-automatic = Automaticky (ECB)
rate-mode-ecb_for_date = ECB k datu
rate-mode-manual = Ručně
fx-rate-from = Kurz ze dne { $date }
fx-later-date = Datum kurzu je po datu dokladu.
