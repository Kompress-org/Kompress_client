
conversion-required = Kötelező
conversion-convert = Átváltás
conversion-target = Célpénznem
conversion-name = Létrehozott oszlop neve (nem kötelező)
conversion-date = Dátum forrása
conversion-date-required = Először adjon hozzá egy kötelező DATE oszlopot az átváltáshoz.
conversion-date-in-use = Ezt a dátumoszlopot egy átváltás használja.
conversion-read-only = Csak olvasható
conversion-amount = Átváltott összeg
conversion-proof = Átváltási bizonylat
posting-link = Könyvelés kapcsolaton át
posting-target = Könyvelés oszlopba
posting-date = Könyvelés dátuma innen
posting-link-missing = Válassza ki a tábla kapcsolat oszlopát, amelyen át könyvel.
posting-target-missing = Adja meg a napló oszlopot, amelybe könyvel.
posting-date-required = A szöveges könyveléshez kötelező DATE oszlop kell a dátumhoz.
link-mode-invalid = A hivatkozás módja LOOKUP vagy COPIED lehet.
linked-value-mode-needs-copied = A(z) { $link } hivatkozás COPIED, ezért a rajta át olvasott értékeknek is COPIED típusúnak kell lenniük.
posting-column-in-use = Ezt az oszlopot egy naplókönyvelés használja.

conversion-nothing-used = Nincs átváltandó összeg: ehhez a sorhoz nem használtak árfolyamot

conversion-info-converts-to = Átváltás erre
conversion-info-accounting-currency = Könyvelési pénznem
conversion-info-date-from = Dátum innen
conversion-info-status = Állapot
conversion-info-waiting = Összegre, pénznemre vagy dátumra vár
conversion-info-nothing = Nincs mit átváltani (már { $currency })
conversion-info-will-convert = Átváltásra kerül
conversion-info-details = Részletek
conversion-info-unavailable = Nem érhető el
conversion-info-original = Eredeti
conversion-info-converted = Átváltott
conversion-info-rate = Árfolyam
conversion-info-source = Forrás
conversion-info-method = Módszer
conversion-info-basis-date = Alapdátum
conversion-info-rate-date = Árfolyam dátuma
conversion-info-reason = Indoklás
conversion-info-by = Választotta
conversion-info-at = Időpont
conversion-info-proof = Bizonylat
conversion-info-next = Következő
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
rate-waiting = Árfolyamra vár
rate-waiting-next = Módosítsa a sor árfolyammódját, vagy mentse újra a sort

healthcheck-title = Árfolyamra váró sorok
healthcheck-description = Árfolyamra váró sorok keresése
healthcheck-ready = Minden sorhoz van árfolyam
healthcheck-cut-off = Árfolyamra váró sorok — a lista csonkolva
healthcheck-search = Várakozó sorok keresése
healthcheck-table = Tábla
healthcheck-record = Rekord
healthcheck-column = Összeg oszlopa
healthcheck-amount = Összeg
healthcheck-target = Célpénznem
healthcheck-date = Dátum
healthcheck-usage = Használat: healthcheck [profil]; előbb válasszon profilt
healthcheck-failed = Az ellenőrzés sikertelen: { $error }
rate-mode-none = Nincs (automatikus)
rate-mode-date = Csak dátum
rate-mode-rate = Csak árfolyam
rate-mode-date-and-rate = Dátum és árfolyam
rate-preview-review = Mentés előtt ellenőrizze az árfolyam előnézetét.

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

column-required-by = szükséges ehhez: { $columns }

add-logic-enforcement-strict = Szigorú számítás
add-logic-enforcement-overridable = Felülírható számítás
forms-script-override = Felülírva { $actual } · Várt érték { $expected } · :reset_calculated
forms-copied-override = Felülírva { $actual } · Másolt érték { $expected } · :reset_calculated
