# ============================================================================
# Slovak (sk) locale. Keys must stay identical to locales/en/main.ftl.
# Only the values (right of "=") are translated. See translations.md.
# ============================================================================

# --- Common / shared (buttons, generic words used on many pages) ----------
common-ok = OK
common-cancel = Zrušiť
common-close = Zavrieť
common-yes = Áno
common-no = Nie
common-save = Uložiť
common-create-new = Vytvoriť nový
common-edit = Upraviť
common-back = Späť
common-submit = Odoslať
common-confirm = Potvrdiť
common-delete = Vymazať
common-remove = Odstrániť
common-unknown = Neznáme
common-return = Návrat
common-force-close = Vynútiť zatvorenie
common-logout = Odhlásiť sa

# --- Login page (src/pages/login) -----------------------------------------
login-title = Prihlásenie
login-button-login = Prihlásiť sa
login-button-return = Späť
login-button-register = Registrovať sa
login-server-status = Server: { $endpoint } · pripojené

# --- Register page (src/pages/register) -----------------------------------
register-title = Registrácia
register-button-register = Registrovať sa
register-button-return = Späť
register-optional-fields-hint = * sú voliteľné polia

# --- Change password page (src/pages/change_password) ----------------------
password-title = Zmena hesla
password-reset-title = Obnovenie hesla používateľa
password-button-change = Zmeniť heslo
password-button-reset = Obnoviť heslo
password-button-return = Späť
password-empty-current-hint = Pri čerstvo vytvorenom účte nechajte aktuálne heslo prázdne.
password-reset-hint = Zadajte používateľské meno účtu s nižšou rolou a jeho nové heslo.
dialog-password-success-title = Heslo zmenené
dialog-password-reset-success-title = Heslo obnovené
dialog-password-failed-title = Zmena hesla zlyhala
dialog-password-reset-failed-title = Obnovenie hesla zlyhalo
dialog-password-error-title = Chyba hesla
password-changed-message = Vaše nové heslo je aktívne.
password-reset-message = Nové heslo používateľa je aktívne.
field-current-password = Aktuálne heslo
field-new-password = Nové heslo
field-confirm-new-password = Potvrdiť nové heslo
error-new-password-empty = Nové heslo je povinné
error-password-mismatch = Nové heslá sa nezhodujú
error-reset-username-empty = Používateľské meno je povinné
error-not-authenticated = Nie ste prihlásený. Prihláste sa znova.
error-auth-client-creation = Nepodarilo sa pripojiť k overovacej službe.

# --- Admin page (src/pages/admin) -----------------------------------------
admin-title = Administrácia
admin-profiles-title = Profily
admin-details-title = Podrobnosti
admin-no-profiles = Žiadne profily
admin-select-profile = Vyberte profil
admin-btn-add-logic = Pridať logiku
admin-btn-add-validation = Pridať validáciu
admin-btn-add-rules = Pridať pravidlá
admin-btn-add-table = Pridať tabuľku

# --- Import / Export pages (src/pages/import_export) -----------------------
import-title = Import
import-csv-header-title = Hlavička CSV
import-progress-title = Priebeh
import-no-header = Nie je načítaná žiadna hlavička.
export-title = Export
export-data-title = Údaje
export-no-data = Nie sú načítané žiadne údaje na export.

# --- Table definition (src/pages/add_table) -------------------------------
add-table-title = Vytvoriť definíciu tabuľky

# --- Logic script (src/pages/add_logic) -----------------------------------
add-logic-title = Pridať nový logický skript

# --- Column validation (src/pages/add_validation*) ------------------------
add-validation-title = Pridať validáciu stĺpca
validation-rules-title = Pravidlá
validation-rule-type-title = Typ pravidla
validation-add-rule-title = Pridať pravidlo
validation-live-form-title = Živý formulár
validation-examples-title = Príklady
validation-preview-title = Náhľad

# --- Picker (src/picker) --------------------------------------------------
picker-admin-title = administračné objekty
picker-admin-placeholder = hľadajte tabuľky alebo použite %profile, %table, %dependency, %column, %script
picker-no-admin-objects = Žiadne administračné objekty nezodpovedajú tomuto dopytu.
picker-no-columns = Nenašli sa žiadne zodpovedajúce stĺpce tabuľky.
picker-loading-rows = Načítavajú sa zodpovedajúce riadky...
picker-order-by = Zoradiť podľa
picker-select-order = Vyberte stĺpec a smer zoradenia.
picker-no-rows = Žiadne riadky nezodpovedajú tomuto dopytu.
picker-select-row = Vyberte riadok na načítanie do formulára.
picker-no-logic-refs = Pre túto tabuľku ešte nie sú načítané žiadne odkazy na logiku.
preview-select-rule = Vyberte pravidlo v Pravidlách na zobrazenie náhľadu.

# Object-type scope labels (picker category chips)
object-type-profile = Profil
object-type-table = Tabuľka
object-type-dependency = Závislosť
object-type-column = Stĺpec
object-type-data = Údaje
object-type-script = Skript

# --- Command palette / keybindings picker (src/command_palette) -----------
palette-keybindings-title = Klávesové skratky
palette-search-keybindings = Hľadať klávesové skratky
palette-no-keybindings = Žiadne klávesové skratky nezodpovedajú tomuto dopytu.

# --- Validation set / rule library pickers (add_validation_set) -----------
picker-search-global-rules = Hľadať globálne pravidlá
picker-no-global-rules = Žiadne globálne pravidlá nezodpovedajú tomuto dopytu.
picker-search-sets-and-rules = Hľadať sady a globálne pravidlá
picker-no-sets-or-rules = Žiadne sady ani globálne pravidlá nezodpovedajú tomuto dopytu.

# --- Render / panes (src/ui/handlers/render.rs) ---------------------------
pane-form-buffers-only = Tento rozdelený panel dokáže zobraziť iba formulárové buffery.

# --- Common dialog buttons (extra) ----------------------------------------
common-discard = Zahodiť
common-continue = Pokračovať
common-menu = Ponuka
common-exit = Ukončiť
common-import = Import
common-export = Export
common-preview = Náhľad
common-print = Tlač
button-export-head = Exportovať hlavičku

# --- Print page (src/pages/print) -----------------------------------------
print-title = Tlač
print-templates-title = Šablóny
print-targets-title = Cieľový JSON
print-sources-title = Zdroje
print-selection-title = Výber
print-no-templates = Nenašli sa žiadne tlačové šablóny.
print-no-targets = Táto šablóna nedeklaruje žiadne vstupné polia.
print-no-form-context = Otvorte túto stránku príkazom :print z formulára na mapovanie dát aktuálneho riadka.
print-select-source-hint = Vyberte zdroj na namapovanie tohto cieľa.

# --- Save / Import / Export result dialogs (async_results, *_logic) --------
dialog-save-success-title = Uloženie úspešné
dialog-save-failed-title = Uloženie zlyhalo
dialog-row-stale-title = Riadok sa zmenil na serveri
dialog-row-id-conflict-title = ID riadka je už obsadené
dialog-row-id-conflict-message = Vytvoriť tieto údaje ako nový riadok s novo prideleným ID?
dialog-save-error-title = Chyba uloženia
dialog-server-error-title = Požiadavka na server zlyhala
dialog-computed-refresh-failed-title = Vypočítaná hodnota nie je dostupná
dialog-import-success-title = Import úspešný
dialog-import-failed-title = Import zlyhal
dialog-import-blocked-title = Import zablokovaný
dialog-export-success-title = Export úspešný
dialog-export-failed-title = Export zlyhal

# --- Status-bar messages (interaction.command_message) --------------------
status-save-failed = Uloženie zlyhalo: { $error }
status-save-cancelled = Ukladanie zrušené
status-computed-refresh-failed = Vypočítaná hodnota nie je dostupná: { $error }
status-import-failed = Import zlyhal: { $error }
status-export-failed = Export zlyhal: { $error }
status-cannot-close-only-pane = Nemožno zatvoriť jediný panel
status-splits-form-buffers-only = Rozdelenie je momentálne dostupné iba pre formulárové buffery
status-split-editor-failed = Nepodarilo sa vytvoriť samostatný editor pre rozdelený panel
status-current-row-has-no-preview = Aktuálny riadok nemá náhľad typu { $kind }.
status-loading-table = Načítavajú sa údaje pre { $profile }.{ $table }...
status-error-loading-table = Chyba pri načítaní tabuľky: { $error }
status-error-loading-data = Chyba pri načítaní údajov: { $error }
status-new-entry = Nový záznam pre { $profile }.{ $table }
status-import-already-complete = Import je už dokončený pre uložený priebeh.
status-export-hint = Nastavte cestu a názov súboru pre export, potom exportujte.
status-intro-buffer-reset = Úvodný buffer obnovený

# --- Export / import validation (bail!) -----------------------------------
error-export-profile-table-required = Pre export je potrebný cieľový profil a tabuľka
error-export-preview-profile-table-required = Pre náhľad exportu je potrebný cieľový profil a tabuľka
error-import-profile-required-head = Na export hlavičky importu je potrebný cieľový profil
error-csv-empty = Súbor CSV je prázdny
error-csv-missing-table-column-header = V súbore CSV chýba riadok hlavičky tabuľky alebo stĺpca
error-csv-missing-column-header = V súbore CSV chýba riadok hlavičky stĺpca
error-csv-header-no-match = Hlavička CSV nezodpovedá vybraným ani dostupným tabuľkám importu
error-import-profile-table-required = Je potrebný cieľový profil a tabuľka
error-no-profiles-for-import = Nie sú dostupné žiadne profily na odvodenie cieľa importu
error-csv-path-required = Je potrebná cesta k súboru CSV
error-no-profile-for-tables = Nepodarilo sa nájsť profil obsahujúci tabuľky: { $tables }
error-selected-profile-unavailable = Vybraný profil '{ $name }' nie je dostupný

# --- Loading / progress dialogs (show_loading_dialog / show_loading) ------
loading-saving-title = Ukladá sa
loading-please-wait = Čakajte prosím...
loading-table-title = Načítava sa tabuľka
loading-registering-title = Registruje sa
loading-authentication-title = Overovanie
loading-connecting = Pripája sa k serveru...
loading-import-title = Import
loading-processing-csv = Spracúva sa import CSV...

# --- Auth dialogs (login / register logic) --------------------------------
dialog-login-success-title = Prihlásenie úspešné
dialog-login-failed-title = Prihlásenie zlyhalo
dialog-login-error-title = Chyba prihlásenia
error-username-empty = Používateľské meno nemôže byť prázdne.
dialog-register-success-title = Registrácia úspešná
dialog-register-failed-title = Registrácia zlyhala

# --- Inline validation / error messages (form save & input checks) --------
error-no-target-table = Nie je vybraná cieľová tabuľka.
error-no-target-table-name = Nie je vybraný názov cieľovej tabuľky.
error-table-name-empty = Názov tabuľky nemôže byť prázdny.
error-table-needs-column = Tabuľka musí mať aspoň jeden stĺpec.
error-rule-name-empty = Názov pravidla nemôže byť prázdny.
error-set-name-empty = Názov sady nemôže byť prázdny.
error-profile-name-empty = Nemožno uložiť: názov profilu je prázdny
status-table-saved = Tabuľka '{ $name }' bola úspešne uložená.
error-server-save-table = Serveru sa nepodarilo uložiť tabuľku: { $detail }
error-server-save-table-unknown = Serveru sa nepodarilo uložiť tabuľku (neznámy dôvod).
error-set-needs-rule-source = Položka validačnej sady musí poskytnúť zdroj pravidla.
error-set-needs-one-rule = Validačná sada musí obsahovať aspoň jednu položku pravidla.
error-global-rule-name-required = Pre položky globálneho pravidla je potrebný názov globálneho pravidla.
error-global-rule-not-loaded = Globálne pravidlo '{ $name }' nie je načítané.
error-global-rule-id-not-loaded = Globálne pravidlo s id '{ $id }' nie je načítané.
error-global-rule-no-payload = Globálne pravidlo '{ $name }' nemá žiadny validačný obsah.
error-global-rule-id-no-payload = Globálne pravidlo s id '{ $id }' nemá žiadny validačný obsah.
error-no-stored-validation-column = Nie je vybraný žiadny uložený validačný stĺpec na odstránenie.
error-validation-set-unavailable = Validačná sada '{ $name }' už nie je dostupná.
error-global-rule-unavailable = Globálne validačné pravidlo '{ $name }' už nie je dostupné.
error-invalid-boolean = Neplatná logická hodnota '{ $value }'. Použite yes alebo no.
error-must-be-positive-int = { $label } musí byť kladné celé číslo.
error-unsupported-char-rule = Nepodporovaný druh znakového pravidla.
error-rule-value-needs-regex = Hodnota pravidla musí obsahovať regulárny výraz.
error-rule-value-one-char = Hodnota pravidla musí byť presne jeden znak pre Presný znak.
error-one-of-one-char = Každá položka Jeden zo znakov musí byť presne jeden znak.
error-rule-value-csv = Hodnota pravidla musí obsahovať znaky oddelené čiarkami pre Jeden zo znakov.
error-rule-start-required = Pre Vlastný rozsah je potrebný Začiatok pravidla.
error-rule-end-required = Pre Vlastný rozsah je potrebný Koniec pravidla.
error-rule-start-gt-end = Začiatok pravidla nemôže byť väčší ako Koniec pravidla.
error-min-gt-max = Minimálna dĺžka nemôže byť väčšia ako Maximálna dĺžka.
error-mask-char-one = Znak vstupu masky musí byť presne jeden znak.
error-pending-has-no-column = Čakajúce validačné priradenie nemá cieľový stĺpec.
error-column-no-source = Stĺpec '{ $column }' nemá vybraný zdroj validácie.
error-selected-global-rule-no-payload = Vybrané globálne pravidlo '{ $name }' nemá žiadny validačný obsah.
error-assign-one-column = Priraďte validačnú sadu alebo globálne pravidlo aspoň k jednému stĺpcu.
error-save-clear-pending = Pred odstránením uloženej validácie uložte alebo vymažte čakajúce validačné priradenia.

# --- Validation library status messages (non-fatal hints) -----------------
status-nothing-selected-assignment = V hľadaní validačného priradenia nie je nič vybrané.
status-nothing-selected-set = V hľadaní knižnice validačných sád nie je nič vybrané.
status-remove-stored-first = Pred priradením inej sady alebo pravidla odstráňte uloženú validáciu.
status-select-column-first = Pred priradením položky validačnej knižnice vyberte stĺpec.
status-no-set-draft-waiting = Žiadny návrh validačnej sady nečaká na toto súkromné pravidlo.

# --- Confirmation / action dialogs ----------------------------------------
dialog-delete-column-title = Vymazať stĺpec
dialog-discard-new-set-title = Zahodiť novú sadu
dialog-discard-new-set-message = Zahodiť tento návrh novej sady a vrátiť sa do knižnice?
dialog-discard-rule-title = Zahodiť zmeny pravidla
dialog-discard-rule-message = Zahodiť zmeny pre tento vybraný typ pravidla a vrátiť sa k výberu typu pravidla?
dialog-close-unsaved-buffer-title = Neuložené zmeny
dialog-close-unsaved-buffer-message = Zahodiť neuložené zmeny a zatvoriť tento buffer?

# --- Intro page buttons (src/pages/intro) ---------------------------------
intro-forms-title = Formuláre
intro-workspace = Pracovný priestor: { $profile }
intro-theme = Téma: { $name }
intro-table-number-hint = Zadajte číslo tabuľky a stlačte Enter
intro-table-number-invalid = Tabuľka s číslom { $number } nie je dostupná.
intro-btn-continue = Otvoriť formuláre
intro-btn-admin = Administrácia
intro-btn-auth = Autentifikácia
intro-btn-login = Prihlásenie
intro-btn-register = Registrácia
intro-btn-document-archive = Dokumenty
intro-btn-keybindings = Klávesové skratky
auth-title = Autentifikácia

# --- Intro / continue-profile dialogs (src/pages/intro) -------------------
dialog-no-profile-selected-title = Žiadny profil nie je vybraný
dialog-no-profile-selected-message = Najprv vyberte profil na stránke mimo administrácie.
dialog-profile-missing-title = Chýbajúci profil
dialog-profile-missing-message = Profil '{ $profile }' už nie je dostupný.
dialog-continue-failed-title = Pokračovanie zlyhalo
dialog-continue-failed-message = Nepodarilo sa načítať { $profile }.{ $table }: { $error }

# --- Field labels (used inside composed messages) -------------------------
field-user-id = ID používateľa
field-username = Používateľské meno
field-email = E-mail
field-role = Rola
field-rule-start = Začiatok pravidla
field-rule-end = Koniec pravidla
field-min-length = Minimálna dĺžka
field-max-length = Maximálna dĺžka
field-export-path = Cesta exportu
field-filename = Názov súboru
field-target-profile = Cieľový profil
field-target-table = Cieľová tabuľka
field-csv-path = Cesta CSV
field-set-name = Názov sady
field-description = Popis
field-display-equation = Zobrazená rovnica
field-global-rule-name = Názov globálneho pravidla
field-item-name = Názov položky
field-item-description = Popis položky
field-logic-name = Názov logiky
field-preset = Predvoľba
field-required = Povinné
field-count-mode = Režim počítania
field-character-rule = Znakové pravidlo
field-rule-scope = Rozsah pravidla
field-rule-value = Hodnota pravidla
field-allowed-values = Povolené hodnoty
field-allow-empty = Povoliť prázdne
field-case-insensitive = Nerozlišovať veľkosť písmen
field-mask-pattern = Vzor masky
field-mask-input-char = Znak masky
field-mask-storage = Uložená maska
field-external-validation = Externá validácia
validation-suggest-mask-storage-raw = Iba vstup používateľa
validation-suggest-mask-storage-formatted = Vstup používateľa so znakmi masky
error-mask-storage-mode = Ukladanie masky musí byť raw alebo formatted
field-rule-name = Názov pravidla
field-email-optional = E-mail (voliteľné)
field-password-optional = Heslo (voliteľné)
field-confirm-password = Potvrdiť heslo
field-role-optional = Rola (voliteľné)
field-timezone = Časové pásmo
field-phone-country = Krajina telefónneho čísla (ISO kód)
register-success-heading = Registrácia úspešná!
login-success-heading = Prihlásenie úspešné!

# ============================================================================
# Additions (Slovak) — mirror of en additions.
# ============================================================================

# --- Admin selection dialogs ----------------------------------------------
dialog-no-table-selected-title = Nie je vybraná tabuľka
dialog-no-column-selected-title = Nie je vybraný stĺpec
admin-select-profile-import-export = Najprv vyberte profil pre import alebo export údajov.
admin-select-table-import-export = Najprv vyberte tabuľku pre import alebo export údajov.
admin-select-table-for-column = Najprv vyberte tabuľku pre výber stĺpca.
admin-select-profile-for-table = Najprv vyberte profil pre výber tabuľky.
admin-select-profile-add-logic = Najprv vyberte profil pre pridanie logiky.
admin-select-table-add-logic = Najprv vyberte tabuľku pre pridanie logiky.
admin-table-unavailable = Vybraná tabuľka už nie je dostupná.
admin-select-column-add-logic = Najprv vyberte stĺpec pre pridanie logiky.
admin-column-unavailable = Vybraný stĺpec už nie je dostupný.
admin-select-profile-add-validation = Najprv vyberte profil pre pridanie validácie.
admin-select-table-add-validation = Najprv vyberte tabuľku pre pridanie validácie.

# --- Save / Remove error dialogs ------------------------------------------
dialog-remove-error-title = Chyba odstránenia
dialog-assignment-removed-title = Priradenie odstránené
dialog-assignment-removed-message = Čakajúce priradenie validácie bolo odstránené z vybraného stĺpca.
error-cannot-save-no-target-table = Nedá sa uložiť: nie je vybraná cieľová tabuľka
error-cannot-save-logic-name-empty = Nedá sa uložiť: názov logiky je prázdny
error-cannot-save-target-column = Nedá sa uložiť: nie je vybraný cieľový stĺpec
error-cannot-save-script-empty = Nedá sa uložiť: obsah skriptu je prázdny
error-cannot-remove-no-target-table = Nedá sa odstrániť: nie je vybraná cieľová tabuľka
error-no-stored-validation-to-remove = Vybraný stĺpec nemá uloženú validáciu na odstránenie.
error-save-cancel-pending-before-remove = Pred odstránením uloženej validácie uložte alebo zrušte čakajúce priradenia.
error-cannot-save-table-name-empty = Nedá sa uložiť: názov tabuľky je prázdny
error-cannot-save-no-columns = Nedá sa uložiť: nie sú definované žiadne stĺpce

# --- Command / status messages --------------------------------------------
status-login-dialog-closed = Prihlasovacie okno zatvorené
status-logged-out = Úspešne odhlásený
status-import-completed = Import dokončený.
status-deletion-cancelled = Odstránenie zrušené.
status-select-profile-retry = Vyberte profil a skúste znova.
status-rule-changes-kept = Zmeny pravidla zachované.
status-new-set-draft-kept = Koncept novej sady zachovaný.
status-dialog-closed = Okno zatvorené.
status-input-updated = Vstup aktualizovaný.
status-no-changes = Žiadne zmeny na uloženie.
status-entry-updated = Záznam aktualizovaný.
status-entry-created = Nový záznam vytvorený.
status-saved-waiting = { $count ->
    [one] Uložené. { $count } suma čaká na výmenný kurz. Zobrazte ju príkazom { $command }
    [few] Uložené. { $count } sumy čakajú na výmenný kurz. Zobrazte ich príkazom { $command }
   *[other] Uložené. { $count } súm čaká na výmenný kurz. Zobrazte ich príkazom { $command }
}
status-goto-definition-row = Otvorené { $table }, záznam { $id }.
status-goto-definition-new = Otvorený nový záznam v { $table }.
status-goto-definition-unavailable = Toto pole neodkazuje na inú tabuľku.

# --- Logic references picker ----------------------------------------------
picker-logic-refs-title = odkazy logiky
picker-logic-refs-placeholder = hľadajte stĺpce alebo použite %table, %column, %kind
picker-no-logic-refs-match = Tomuto dopytu nezodpovedajú žiadne odkazy skriptu.
object-type-kind = Druh
object-type-target = Cieľ
picker-target-column = Cieľový stĺpec { $column }

# --- Add logic preview pane -----------------------------------------------
add-logic-script-preview = Náhľad skriptu
add-logic-press-enter-pane = Stlačením Enter otvoríte panel skriptu
add-logic-insert-mode-hint = Vnútri panela použite i/a na vstup do režimu vkladania

# --- Validation set buttons & preview panes -------------------------------
validation-set-btn-new-set = Nová sada
validation-set-btn-save-set = Uložiť sadu
validation-set-btn-unselect = Zrušiť výber
validation-set-btn-private-rule = Súkromné pravidlo
validation-set-btn-global-rule = Globálne pravidlo
validation-set-rule-preview-title = Náhľad pravidla
validation-set-set-preview-title = Náhľad sady
validation-set-scope-global-rule = Globálne pravidlo
validation-set-scope-validation-set = Validačná sada
validation-set-kind-set = Validačná sada
validation-set-kind-global-rule = Globálne pravidlo
validation-set-no-description = Bez popisu
validation-set-rule-count = { $count ->
    [one] { $count } pravidlo
    [few] { $count } pravidlá
   *[other] { $count } pravidiel
}
validation-set-preview-pane = Náhľad
validation-set-no-rule-selected = Nie je vybrané žiadne pravidlo.
validation-set-no-rules-preview = Žiadne pravidlá na náhľad.
validation-set-preview-unavailable = Náhľad nedostupný: { $error }
validation-set-set-rules-pane = Pravidlá sady
validation-set-global-rules-pane = Globálne pravidlá
validation-set-library-pane = Knižnica
validation-set-no-private-global-loaded = Nie sú načítané žiadne súkromné ani globálne pravidlá.
validation-set-no-sets-or-rules-loaded = Nie sú načítané žiadne sady ani globálne pravidlá.
validation-set-select-library-preview = Vyberte sadu alebo globálne pravidlo v Knižnici pre náhľad.

# --- Add table UI headers & empty states ----------------------------------
table-header-index = Index
table-header-name = Názov
table-header-type = Typ
table-header-mode = Režim
table-header-table = Tabuľka
table-header-sel = Výber
table-header-column = Stĺpec
table-header-option = Možnosť
table-header-created-by = Vytvoril
table-no-columns = Žiadne stĺpce
table-no-existing-tables = Žiadne existujúce tabuľky
table-no-user-columns = Žiadne používateľské stĺpce

# --- Add table field labels & inline validation ---------------------------
field-profile-name = Názov profilu
field-table-name = Názov tabuľky
field-column-name = Názov stĺpca
error-table-name-conflict = Tabuľka s názvom '{ $table }' už existuje v profile '{ $profile }'. Zvoľte iný názov tabuľky.
error-add-column-first = Pred pokračovaním pridajte aspoň jeden stĺpec
error-column-prefixed = Stĺpec '{ $column }': { $error }
error-both-name-type-required = Vyžaduje sa názov aj typ stĺpca
error-column-name-exists = Názov stĺpca už existuje
error-no-columns-marked = Žiadne stĺpce nie sú označené. Označte stĺpce pomocou [*] na ich odstránenie.
status-column-added = Stĺpec '{ $column }' úspešne pridaný
status-columns-deleted = { $count ->
    [one] Odstránený { $count } stĺpec
    [few] Odstránené { $count } stĺpce
   *[other] Odstránených { $count } stĺpcov
}
error-profile-name-reserved = Názov profilu je rezervovaný a nedá sa použiť
error-identifier-empty = { $label } nemôže byť prázdny
error-identifier-whitespace = { $label } nemôže mať medzery na začiatku ani na konci
error-identifier-underscore = { $label } nemôže začínať podčiarkovníkom
error-identifier-number = { $label } nemôže začínať číslom
error-identifier-too-long = { $label } prekračuje limit 63 znakov
error-identifier-charset = { $label } môže obsahovať iba malé písmená, čísla a podčiarkovníky
error-identifier-reserved-table = { $label } nemôže byť 'id', 'deleted', 'created_at', 'row_revision' ani končiť na '_id'
error-invalid-field-type = Neplatný typ poľa: { $type }
error-precision-min = Precision musí byť >= 1
error-scale-gt-precision = Scale nemôže byť > precision
error-decimal-arg-signs = { $label } nemôže mať explicitné znamienka plus/mínus
error-decimal-arg-whole = { $label } musí byť celé číslo
error-decimal-arg-leading-zeros = { $label } nemôže mať úvodné nuly
error-decimal-arg-invalid-chars = { $label } obsahuje neplatné znaky
error-decimal-arg-invalid = Neplatný { $label }

# --- Export / CSV parse errors --------------------------------------------
error-export-path-missing = Cesta exportu '{ $path }' neexistuje
error-csv-unterminated-quote = Záznam CSV má neukončené pole v úvodzovkách

# ============================================================================
# Round 2 additions (Slovak).
# ============================================================================

dialog-stored-validation-title = Uložená validácia
import-csv-headers-row = Hlavičky CSV importu
import-progress-status = Stav:
import-progress-rows = Pripravené riadky:
import-progress-inserted = Zapísané riadky:
import-progress-last-id = Posledné zdrojové id:
import-progress-last-error = Posledná chyba:
status-closed-returned-intro = Zatvorené '{ $name }' - návrat na Úvod
status-closed-buffer = Zatvorené '{ $name }'
status-buffer-close-failed = Buffer '{ $name }' sa nepodarilo zatvoriť

rp-empty = Prázdne
rp-at-min = Na minime
rp-too-short = Príliš krátke
rp-above-min = Nad minimom
rp-at-max = Na maxime
rp-too-long = Príliš dlhé
rp-allowed = Povolené
rp-other = Iné
rp-mask = Maska
rp-fits = Vyhovuje
rp-short = Krátke
rp-overflow = Preplnené
rp-check = Kontrola
rp-result = Výsledok
rp-unavailable = Nedostupné
rp-rejected = Zamietnuté
rp-pass = Prejde
rp-fail = Zlyhá
rp-blocked-required = blokované: povinné
rp-passes = prejde
rp-fails-below = zlyhá pod { $limit }{ $unit }
rp-fails-above = zlyhá nad { $limit }{ $unit }
rp-blocked-not-allowed = blokované: nepovolené
rp-blocked = blokované
rp-slot = pozícia '{ $char }'
rp-incomplete-display = neúplné zobrazenie
rp-extra-input-ignored = nadbytočný vstup ignorovaný
rp-pending-external = čaká na externú kontrolu
rp-external-disabled = externá kontrola vypnutá
rp-updates-field = aktualizuje stav poľa
rp-stays-pending = zostáva čakajúce
rp-all-digits = samé číslice
rp-a-blocked = A je blokované
rp-letters-only = iba písmená
rp-7-blocked = 7 je blokované
rp-letters-digits = písmená a číslice
rp-dash-blocked = - je blokované
rp-exact-match = presná zhoda
rp-needs = potrebuje { $char }
rp-listed-value = uvedená hodnota
rp-not-listed = neuvedené
rp-matches = zodpovedá { $pattern }
rp-outside-pattern = mimo vzoru
rp-outside-rule = mimo pravidla
rp-checked-at = kontrolované na { $scope }

# ============================================================================
# Round 3 additions (Slovak).
# ============================================================================
common-na = N/A
admin-all-profiles = Všetky profily
admin-select-table-first = Najprv vyberte tabuľku.
admin-no-user-columns = Žiadne dostupné používateľské stĺpce.
admin-no-profile-structure = Štruktúra profilu nie je dostupná.
admin-tables-heading = Tabuľky
admin-no-tables = Žiadne dostupné tabuľky.
admin-depends-none = závisí od: žiadne
admin-depends-on = závisí od: { $deps }
admin-press-enter-profile = Stlačením Enter vyberte alebo zrušte výber tohto profilu.
admin-profile-label = Profil:
status-picker-data-failed = Nepodarilo sa pripraviť dáta výberu: { $error }

status-nothing-reverted = Nič sa nevrátilo.
status-unsaved-changes = Neuložené zmeny. Pred navigáciou uložte (Ctrl+S) alebo vráťte (Ctrl+R).
error-validation-char-constraint = Validácia zlyhala pre stĺpec '{ $column }': znak '{ $char }' na pozícii { $position } nespĺňa nastavené obmedzenie

picker-current-table-title = { $table } riadkov
picker-profile-rows-title = { $profile } riadkov profilu
picker-loading-latest-rows = Načítavajú sa najnovšie riadky...
picker-type-to-search = Píšte pre vyhľadávanie v tomto profile.
picker-no-reference-targets = Tomuto dopytu nezodpovedajú žiadne cieľové odkazy.
picker-no-target-columns = Tomuto dopytu nezodpovedajú žiadne cieľové stĺpce.
picker-search-failed = Vyhľadávanie zlyhalo: { $error }
picker-search-failed2 = Vyhľadávanie vo výbere zlyhalo: { $error }

common-unnamed = (bez názvu)
validation-set-no-description-inline = bez popisu
validation-set-private-tag = [SÚKROMNÉ]

add-logic-script-hint = Skript  @column  @table.column

cmdline-incomplete = [Neúplné]
cmdline-unknown = [Neznáme: { $cmd }]
cmdline-invalid-path = [Neplatný formát cesty]
cmdline-load-error = [Chyba načítania: { $error }]

status-preview-failed = Náhľad zlyhal: { $error }
status-export-head-failed = Export hlavičky zlyhal: { $error }
error-export-head-dir = Nepodarilo sa vytvoriť adresár hlavičky exportu '{ $path }'
error-export-head-file = Nepodarilo sa vytvoriť súbor hlavičky exportu '{ $path }'

status-load-columns-failed = Nepodarilo sa načítať stĺpce pre '{ $table }': { $error }
status-row-search-failed = Vyhľadávanie riadkov zlyhalo: { $error }

validation-suggest-characters = Znaky
validation-suggest-bytes = Bajty
validation-suggest-display-width = Zobrazená šírka
validation-suggest-custom = Vlastné
validation-suggest-required-text = Povinný text
validation-suggest-exact-10 = Presne 10 číslic
validation-suggest-phone = Telefónne číslo (10 číslic)
validation-suggest-enum-list = Zoznam povolených hodnôt
validation-suggest-none = Žiadne
validation-suggest-alphabetic = Abecedné
validation-suggest-numeric = Číselné
validation-suggest-alphanumeric = Alfanumerické
validation-suggest-exact-char = Presný znak
validation-suggest-one-of = Jeden zo znakov
validation-suggest-regex = Regulárny výraz
validation-suggest-all-chars = Všetky znaky
validation-suggest-first-char = Prvý znak
validation-suggest-custom-range = Vlastný rozsah

validation-source-set = SADA { $name }
validation-source-rule = PRAVIDLO { $name }
validation-stored-label = uložená validácia
validation-no-columns-table = Pre túto tabuľku sa nenašli žiadne stĺpce.
validation-loaded-no-validations = Načítaných { $columns } stĺpcov. Pre túto tabuľku nie sú uložené žiadne validácie.
validation-loaded-simplified = Načítaných { $columns } stĺpcov a { $validations } validácií. Niektoré pokročilé pravidlá boli zjednodušené pre '{ $column }'.
validation-loaded = Načítaných { $columns } stĺpcov a { $validations } validácií.
validation-invalid-count-mode = Neplatný režim počítania '{ $mode }'. Použite chars, bytes alebo display_width.
validation-multiple-patterns-warning = Načítaná validácia má viacero pravidiel vzoru; editor zobrazuje iba prvé.
validation-remove-failed = Nepodarilo sa odstrániť validáciu pre stĺpec '{ $column }': { $error }
validation-removed-stored = Uložená validácia pre stĺpec '{ $column }' bola odstránená.
validation-select-set-or-rule = Vyberte sadu alebo globálne pravidlo.
validation-table-id = ID { $id }
validation-not-selected = Nevybrané
validation-no-pending = Žiadne čakajúce priradenie
validation-header-profile = Profil: { $profile }
validation-header-table = Tabuľka: { $table }
validation-header-column = Stĺpec: { $column }  Priradenie: { $assignment }

validation-rule-btn-save-inline = Uložiť inline
validation-rule-btn-save-global = Uložiť globálne
validation-rule-title-private = Pridať pravidlo - súkromné pre sadu
validation-rule-title-global = Pridať pravidlo - globálne
validation-rule-global = globálne
validation-rule-header-profile = Profil: { $profile }
validation-rule-header-target = Cieľ: { $target }
validation-rule-target-private = inline/súkromné pravidlo sady alebo globálne opakovateľné pravidlo
validation-rule-target-global = globálne opakovateľné pravidlo
validation-rule-saved = Validačné pravidlo '{ $name }' uložené.
validation-rule-save-failed = Validačné pravidlo '{ $name }' sa nepodarilo uložiť.

validation-set-duplicate-rule = Validačná sada obsahuje duplicitné pravidlo '{ $name }'.
validation-set-duplicate-rule-id = Validačná sada obsahuje duplicitné id pravidla '{ $id }'.

forms-fx-title = Pravidlá menového precenenia
forms-fx-account = Účet v cudzej mene
forms-fx-mode = Režim precenenia
forms-fx-reason = Dôvod neuplatnenia precenenia
forms-fx-adjustment = Účet oceňovacieho rozdielu
forms-fx-gain = Účet kurzových ziskov
forms-fx-loss = Účet kurzových strát
forms-fx-policy = Pravidlo výmenného kurzu
forms-fx-source = Poskytovateľ kurzu (voliteľné)
forms-fx-period = Preceniť pri
forms-fx-mode-manual = Manuálne — úpravy zaúčtujem sám
forms-fx-mode-automatic = Automaticky — vytvoriť úpravy pri uzavretí
forms-fx-mode-not-applicable = Neuplatňuje sa — vyžaduje sa dôvod
forms-fx-policy-official = Oficiálne zverejnené kurzy
forms-fx-policy-custom = Uložené vlastné kurzy
forms-fx-period-year = Ročnej uzávierke
forms-fx-period-every = Uzavretí každého obdobia
forms-fx-currency-help = Vyberte menu účtu. Pre účet v cudzej mene pridajte pred uzavretím nastavenie do fx_rules.
forms-fx-account-help = Vyberte účet v cudzej mene pomocou návrhov. Prepojený záznam otvoríte prechodom na definíciu. Uložené pravidlo nemožno presunúť na iný účet.
forms-fx-adjustment-help = Len automaticky: vyberte samostatný účet v mene účtovníctva pre oceňovacie rozdiely tohto účtu.
forms-fx-destination-help = Len automaticky: vyberte účtovací účet v mene účtovníctva. Účty rozdielu, zisku a straty musia byť odlišné.
forms-fx-reason-help = Režim Neuplatňuje sa vyžaduje dôvod, prečo tento účet nepotrebuje precenenie.
forms-fx-policy-help = Len automaticky: pomocou návrhov vyberte oficiálne zverejnené alebo uložené vlastné kurzy.
forms-fx-source-help = Voliteľný identifikátor poskytovateľa. Prázdne pole použije nastaveného poskytovateľa. Pri ostatných režimoch pole vymažte.
forms-fx-period-help = Len automaticky: ročná uzávierka alebo každé obdobie. Prázdne znamená ročnú uzávierku. Pri ostatných režimoch pole vymažte.
forms-fx-manual-help = Manuálne: úpravy vypočítate a zaúčtujete sami. Uzavretie nekontroluje ich zaúčtovanie. Vymažte automatické nastavenia.
forms-fx-automatic-help = Automaticky: uzavretie zobrazí a zaúčtuje úpravy; opätovné otvorenie ich stornuje. Vyberte tri cieľové účty a pravidlo kurzu.
forms-fx-not-applicable-help = Neuplatňuje sa: bez automatickej úpravy. Zadajte dôvod a vymažte automatické nastavenia.
forms-fx-unconfigured-help = Pomocou návrhov vyberte Manuálne, Automaticky alebo Neuplatňuje sa. Chýbajúce nastavenie blokuje uzavretie.
forms-fx-select-account = Z návrhov vyberte účet v cudzej mene.
forms-fx-reason-required = Zadajte dôvod pre režim Neuplatňuje sa.
forms-fx-mode-required = Vyberte Manuálne, Automaticky alebo Neuplatňuje sa.
forms-fx-destinations-required = Automatické precenenie vyžaduje účet rozdielu, zisku a straty. Každý vyberte pomocou návrhov.
forms-fx-destinations-distinct = Účty rozdielu, zisku a straty musia byť odlišné.
forms-fx-policy-required = Vyberte oficiálne zverejnené alebo uložené vlastné kurzy.
forms-fx-period-invalid = Vyberte ročnú uzávierku alebo uzavretie každého obdobia.
forms-fx-clear-automatic = Pred použitím režimu Manuálne alebo Neuplatňuje sa vymažte účty rozdielu, zisku, straty, pravidlo kurzu, poskytovateľa a obdobie.

# Keybindings page
keybindings-page-title-preset = Klávesové skratky · { $preset }
keybindings-page-invalid-group = Neplatná konfigurácia
keybindings-page-invalid-entry = Neplatná položka
keybindings-page-invalid-error = { $error }
keybindings-page-invalid-status = ⚠ neplatné
keybindings-page-conflict = ⚠ konflikt
keybindings-page-shadowed = zatienené
keybindings-page-line = riadok { $line }
keybindings-page-source-default = predvolené
keybindings-page-source-config = konfigurácia
keybindings-page-count = { $shown } z { $total }
keybindings-page-problem-count = ⚠ Problémy: { $count }
keybindings-page-search-hint = { $key } hľadať
keybindings-page-query = / { $query }
keybindings-page-empty = Nič nezodpovedá.
keybindings-page-help-search = hľadať
keybindings-page-help-problems = problémy
keybindings-page-help-config = moja konfigurácia
keybindings-page-help-mode = režim
keybindings-page-help-clear = vymazať
keybindings-page-help-press = stlačiť kláves
keybindings-page-help-fold = zbaliť
keybindings-page-help-back = späť
keybindings-page-search-help = Píšte pre hľadanie · ↑/↓ pohyb · Enter zoznam · Esc vymazať hľadanie
keybindings-page-press-help = Stlačte klávesy na vyhľadanie · Esc ukončí (Esc nemožno vyhľadať)
keybindings-page-lookup = Kláves: { $keys }
keybindings-page-lookup-row = { $mode }  { $action }  { $keys }  { $source } { $prefix }
keybindings-page-prefix = (začína týmto klávesom)
keybindings-page-location = [{ $section }] riadok { $line }
keybindings-page-also = Tiež priradené k { $action }: { $location }.
keybindings-page-also-default = V predvolenom nastavení tiež priradené k { $action }.
keybindings-page-also-config = Vo vašej konfigurácii tiež priradené k { $action }.
keybindings-page-default-was = Predvolená skratka bola { $keys }.
keybindings-page-fix-conflict = Oprava: odstráňte jednu z konfliktných skratiek a reštartujte klienta.
keybindings-page-fix-invalid = Oprava: opravte položku konfigurácie a reštartujte klienta.
keybindings-page-restart = Po zmene konfigurácie reštartujte klienta.
keybindings-page-suggestion = Mysleli ste { $action }?
keybindings-page-macro = Makro akcií
keybindings-page-shadow = { $first } v { $winner } zatieni { $shadowed } v { $mode }.
keybindings-page-overlap = V { $mode } zdieľa { $first } a akcia editora { $second } tento kláves. Smerovanie: { $routing }.
keybindings-page-override = V { $mode } vaša konfigurácia nahrádza { $default } za { $user }.
keybindings-page-keymap-first = najprv skratka aplikácie
keybindings-page-canvas-first = najprv skratka editora
keybindings-page-sticky-first = najprv aktívna sekvencia editora

posting-template-select = Vyberte predkontáciu
posting-template-none = V tomto profile nie sú aktívne predkontácie
posting-template-search = Hľadať
posting-template-document = Číslo dokladu
posting-template-date = Dátum zdaniteľného plnenia
posting-template-preview = Náhľad
posting-template-post = Zaúčtovať riadky
posting-template-account = Účet
posting-template-side = Strana
posting-template-amount = Suma
posting-template-values = Ďalšie hodnoty
posting-template-debit = Má dať
posting-template-credit = Dal
posting-template-rows = Riadky
posting-template-totals = Súčty
posting-template-invalid-kind = Neplatný druh vstupu predkontácie
posting-template-invalid-side = Neplatná strana účtovania
posting-template-document-required = Zadajte číslo dokladu
posting-template-invalid-date = Zadajte platný dátum (YYYY-MM-DD)
posting-template-required = Povinná hodnota
posting-template-invalid-record = Zadajte kladné ID riadka
posting-template-missing-money = Chýba peňažná hodnota
posting-template-no-picker = bez výberu
posting-template-table-missing = Prepojená tabuľka sa nenašla
posting-template-closed = Vráťte sa na stránku predkontácie
posting-template-save-again = Náhľad je pripravený. Opätovným uložením zaúčtujete riadky.
posting-template-stale = Náhľad je neaktuálny. Uložením ho obnovíte.
posting-template-missing-preview = Náhľad chýba. Uložením zobrazíte riadky.
posting-template-posted = Zaúčtovaných { $rows } riadkov do tabuľky { $table }.
posting-template-discard-title = Zahodiť rozpracovanú predkontáciu?
posting-template-discard-message = Tento účtovný formulár obsahuje neuložené zmeny.
posting-template-keep-editing = Pokračovať v úpravách
posting-template-discard = Zahodiť

intro-btn-posting-templates = Predkontácie
posting-template-select-profile = Vyberte profil na otvorenie predkontácií.

conversion-required = Povinný
conversion-convert = Konvertovať
conversion-target = Cieľová mena
conversion-name = Názov vytvoreného stĺpca (voliteľný)
conversion-date = Dátum zo stĺpca
conversion-group = Stĺpec kurzu
conversion-rate-definition = Výmenný kurz
conversion-rate-in-use = Tento kurz používa peňažný stĺpec. Najprv odstráňte príslušný prepočet.
journal-short-debit = Na strane Má dať chýba { $amount }
journal-short-credit = Na strane Dal chýba { $amount }
journal-invalid-balance = Neplatný zostatok denníka
formula-new-records = Nové vzorce platia iba pre nové záznamy.
record-change-review = Skontrolovať zmeny záznamov
record-change-inputs = Zmenené vstupy
record-change-revert = Vrátiť { $field }
record-change-manual = Ak chcete vybrať vlastný kurz, zrušte túto kontrolu a zmeňte režim kurzu v rozpísanom zázname.
record-change-more = { $count ->
    [one] a ďalší { $count } záznam, ktorý zmenenú hodnotu iba číta.
    [few] a ďalšie { $count } záznamy, ktoré zmenenú hodnotu iba čítajú.
   *[other] a ďalších { $count } záznamov, ktoré zmenenú hodnotu iba čítajú.
}
record-state-waiting = Čaká sa
record-state-invalid = Neplatná hodnota
record-changed = Záznam sa zmenil. Znova ho načítajte.
record-reload-required = Uložené. Na zobrazenie aktuálnych hodnôt znova načítajte záznam.
conversion-refresh-help = Na upraviteľnom zázname s vlastným kurzom použite :exchange-rates refresh <stĺpec kurzu>.
conversion-rate-changed = Kurz k dátumu { $date }: použili ste { $used }, teraz je { $current }.
conversion-rate-changed-review = Skontrolujte zmenu príkazom :exchange-rates refresh { $column }
conversion-rate-changed-kept = Sumy v tomto zázname zostávajú nezmenené.
conversion-group-mismatch = Pre spoločný kurz použite rovnaké meny a rovnaký stĺpec dátumu.
conversion-owner-link = Odkaz na vlastníka
conversion-posting-link = Zaúčtovať prepočítanú sumu cez
conversion-posting-target = Stĺpec prepočítanej sumy
conversion-owner-required = Na prevzatie kurzu vyberte odkaz na vlastníka.
conversion-group-inherited = Kurz od vlastníka
conversion-date-required = Najprv pridajte povinný stĺpec DATE; konverzia ho vyžaduje.
conversion-date-in-use = Tento dátumový stĺpec sa používa na konverziu.
conversion-read-only = Iba na čítanie
conversion-amount = Prepočítaná suma
conversion-proof = Doklad o konverzii
posting-link = Zapisovať cez prepojenie
posting-target = Zapisovať do stĺpca
posting-date = Dátum zápisu z
posting-link-missing = Vyberte prepojovací stĺpec tejto tabuľky, cez ktorý sa bude zapisovať.
posting-target-missing = Zadajte stĺpec knihy, do ktorého sa bude zapisovať.
posting-date-required = Textový zápis potrebuje povinný stĺpec DATE s dátumom.
link-mode-invalid = Režim odkazu musí byť LOOKUP alebo COPIED.
linked-value-mode-needs-copied = Odkaz { $link } je COPIED, preto hodnoty čítané cez neho musia byť tiež COPIED.
posting-column-in-use = Tento stĺpec používa zápis do knihy.

conversion-nothing-used = Kurz sa nepoužil

conversion-info-converts-to = Prepočíta sa na
conversion-info-accounting-currency = Účtovná mena
conversion-info-date-from = Dátum z
conversion-info-status = Stav
conversion-info-waiting = Čaká sa na sumu, menu alebo dátum
conversion-info-nothing = Nie je čo prepočítať (už { $currency })
conversion-info-will-convert = Prepočíta sa
conversion-info-details = Podrobnosti
conversion-info-unavailable = Nedostupné
conversion-info-original = Pôvodná suma
conversion-info-converted = Prepočítaná suma
conversion-info-rate = Kurz
conversion-info-source = Zdroj
conversion-info-method = Metóda
conversion-info-basis-date = Rozhodný dátum
conversion-info-rate-date = Dátum kurzu
conversion-info-reason = Dôvod
conversion-info-by = Vybral
conversion-info-at = Čas
conversion-info-proof = Doklad
conversion-info-next = Ďalej
rate-menu-title = Výmenné kurzy: { $profile }
rate-menu-default = predvolený { $source }

rate-command-description = Zobraziť kurzy profilu alebo pridať menu a zdroj
rate-command-inspect = Zobraziť nastavenia výmenných kurzov
rate-source-ready = Pripravené
rate-source-pending = Čaká na doplnenie
rate-command-shown = Nastavenia výmenných kurzov sú v dátovom menu
rate-command-added = Pridané { $currency }/{ $source } do { $profile } (predvolený zdroj: { $default })
rate-command-usage = Použitie: exchange-rates PROFILE [FOREIGN_CURRENCY SOURCE [default]]
rate-command-failed = Nastavenia výmenných kurzov zlyhali: { $error }
rate-menu-enabled-sources = Povolené zdroje
rate-waiting = Čaká na kurz
rate-waiting-next = Zmeňte režim kurzu v riadku alebo riadok znova uložte

healthcheck-title = Riadky čakajúce na kurz
healthcheck-description = Nájsť riadky čakajúce na výmenný kurz
healthcheck-ready = Všetko má kurz
healthcheck-cut-off = Riadky čakajúce na kurz — zoznam je skrátený
healthcheck-search = Hľadať čakajúce riadky
healthcheck-table = Tabuľka
healthcheck-record = Záznam
healthcheck-column = Stĺpec sumy
healthcheck-amount = Suma
healthcheck-target = Cieľová mena
healthcheck-date = Dátum
healthcheck-publication = Čaká na zverejnenie
healthcheck-coverage = Čaká na synchronizáciu
healthcheck-unsupported = Nepodporovaná mena
healthcheck-custom = Chýba vlastný kurz
healthcheck-owner = Vyberte kurz v nadradenom zázname
healthcheck-accept = Pripravené na potvrdenie
healthcheck-invalid = Neznámy stav prepočtu
healthcheck-usage = Použitie: healthcheck [profil]; najprv vyberte profil
healthcheck-failed = Kontrola zlyhala: { $error }
rate-preview-review = Pred uložením skontrolujte náhľad kurzu.

import-failure-error = chyba
import-failure-file = súbor
import-failure-database = databáza
import-failure-help = pomoc
import-failure-script = skript
import-failure-inputs = vstupy
import-failure-from = zdroj
import-failure-row-shown = { $table }:{ $id } zobrazené ako „{ $label }“
import-failure-row-plain = { $table }:{ $id }
import-failure-aggregate = { $operation }({ $table }.{ $column }) cez { $count } riadkov = { $value }
import-failure-row = riadok
import-failure-column = stĺpec
import-failure-empty = (prázdne)

column-required-by = potrebné pre { $columns }

add-logic-enforcement-strict = Prísny výpočet
add-logic-enforcement-overridable = Prepisovateľný výpočet
forms-stale-manual = ručne
forms-stale-automatic = automaticky
forms-script-override = Prepísané { $actual } · Očakávané { $expected } · :reset_calculated
forms-copied-override = Prepísané { $actual } · Skopírované { $expected } · :reset_calculated

rate-mode-automatic = Automaticky (ECB)
rate-mode-ecb_for_date = ECB k dátumu
rate-mode-manual = Ručne
fx-rate-from = Kurz z { $date }
fx-later-date = Dátum kurzu je po dátume dokladu.
