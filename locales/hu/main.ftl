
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
import-contract-changed = A(z) { $table } tábla mezői vagy szabályai az előnézet óta megváltoztak. Semmi sem lett importálva. Nyissa meg újra a fájl előnézetét, és ellenőrizze.
import-contract-replaced = A(z) { $table } táblát törölték, és a neve most egy másik tábláé. Semmi sem lett importálva. Ha az új táblába szeretne importálni, nyissa meg újra a fájl előnézetét.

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
link-accepted-revision = Elfogadott módosítás
link-current-revision = Aktuális módosítás
link-source-changed = A forrás megváltozott
save-review-revision = Módosítás
save-review-source = Forrás
save-review-blocked = Negatív egyenleg az alábbi oszlopokban: { $columns }
save-review-hidden = Az Ön számára nem látható további rekordok száma: { $count }
forms-stale-manual = kézi
forms-stale-automatic = automatikus
forms-script-override = Felülírva { $actual } · Várt érték { $expected } · :reset_calculated
forms-copied-override = Felülírva { $actual } · Másolt érték { $expected } · :reset_calculated

record-version-create = Verzió létrehozása
record-version-manual = Kézi verzió
record-version-save-first = Verzió létrehozása előtt mentse a rekordot vagy vesse el a függőben lévő módosításokat.
record-version-unavailable = Ehhez a rekordhoz nem hozhat létre kézi verziót. Ha megváltoztak a tábla beállításai, töltse be újra a rekordot.
record-version-stale = A rekord megváltozott. A verzió létrehozása előtt ellenőrizze újra.
record-version-confirm = Menti a(z) { $profile }.{ $table } #{ $id } rekordot és a kapcsolódó rekordokat „{ $name }” néven? Saját nevet a :save-version parancs után adhat meg.
record-version-created = A(z) { $number }. verzió mentve · { $name }
status-save-failed = A mentés sikertelen. { $error }
