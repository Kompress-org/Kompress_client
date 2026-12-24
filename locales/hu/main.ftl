
field-required = Kötelező
journal-short-debit = A tartozik oldalon hiányzik { $amount }
journal-short-credit = A követel oldalon hiányzik { $amount }
journal-invalid-balance = Érvénytelen naplóegyenleg
posting-link = Könyvelés kapcsolaton át
posting-target = Könyvelés oszlopba
posting-date = Könyvelés dátuma innen
posting-link-missing = Válassza ki a tábla kapcsolat oszlopát, amelyen át könyvel.
posting-target-missing = Adja meg a napló oszlopot, amelybe könyvel.
posting-date-required = A szöveges könyveléshez kötelező DATE oszlop kell a dátumhoz.
link-mode-invalid = A hivatkozás módja LOOKUP vagy COPIED lehet.
linked-value-mode-needs-copied = A(z) { $link } hivatkozás COPIED, ezért a rajta át olvasott értékeknek is COPIED típusúnak kell lenniük.
posting-column-in-use = Ezt az oszlopot egy naplókönyvelés használja.

rate-menu-accounting-currency = Könyvelési pénznem
rate-menu-title = Árfolyamok: { $profile }
rate-menu-default = alapértelmezett { $source }

rate-command-description = Profilárfolyamok megtekintése vagy pénznem és forrás hozzáadása
rate-command-inspect = Árfolyam-beállítások megtekintése
rate-source-ready = Kész
rate-source-pending = Visszamenőleges feltöltésre vár
rate-command-shown = Az árfolyam-beállítások az adatmenüben láthatók
rate-command-added = Hozzáadva: { $currency }/{ $source }, profil: { $profile } (alapértelmezett forrás: { $default })
rate-command-usage = Használat: exchange-rates PROFILE [FOREIGN_CURRENCY SOURCE [default]]
rate-command-failed = Az árfolyam-beállítások lekérése sikertelen: { $error }
rate-menu-enabled-sources = Engedélyezett források

import-failure-error = hiba
import-failure-file = fájl
import-failure-database = adatbázis
import-failure-help = segítség
import-failure-script = szkript
import-failure-inputs = bemenetek
import-failure-from = forrás
import-failure-row-shown = { $table }:{ $id }, megjelenítve: „{ $label }”
import-failure-row-plain = { $table }:{ $id }
import-failure-aggregate = { $operation }({ $table }.{ $column }) összesen { $count } soron = { $value }
import-failure-row = sor
import-failure-column = oszlop
import-failure-empty = (üres)

column-related = Kapcsolódó oszlopok
column-required-by = szükséges ehhez: { $columns }

add-logic-enforcement-strict = Szigorú számítás
add-logic-enforcement-overridable = Felülírható számítás
common-save = Mentés
common-cancel = Mégse
common-ok = OK
common-yes = Igen
common-no = Nem
status-save-cancelled = Mentés megszakítva
save-review-title = Mentés előtt ellenőrizze a módosításokat
save-review-unavailable = Ezek a módosítások nem menthetők
save-review-owner = Tulajdonos
save-review-current = Ez a rekord
save-review-copies = Másolt értékek
save-review-source = Forrás
save-review-blocked = Negatív egyenleg az alábbi oszlopokban: { $columns }
save-review-hidden = Az Ön számára nem látható további rekordok száma: { $count }
forms-stale-manual = kézi
forms-stale-automatic = automatikus
forms-ledger-empty = Nincs mozgás
forms-ledger-automatic = Automatikus { $balance } · :reset_calculated
forms-ledger-changed = A könyvelés azóta változott { $before }
forms-ledger-reload = Az egyenleg ellenőrzéséhez töltse be újra a sort.
forms-script-override = Felülírva { $actual } · Várt érték { $expected } · :reset_calculated
forms-copied-override = Felülírva { $actual } · Másolt érték { $expected } · :reset_calculated
