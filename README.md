# COLA / RDZA — menedżer pakietów i aplikacji

[English](README.en.md) · [Changelog](CHANGELOG)

COLA to menedżer pakietów i aplikacji napisany w Rust, inspirowany `apt`, Pop!_Shop i `pip`.
Zaczynał jako **RDZA**; dziś binarka i pakiet w Cargo nazywają się **cola**, a nazwa RDZA
została w nazwie repozytorium, formacie manifestu (`rdza.toml`), pliku lockfile (`rdza.lock`)
i backendzie budowania **OdRdza**.

> **Status: pre-release.** Projekt rozwija się szybko i nie jest jeszcze stabilnym narzędziem
> produkcyjnym. Najnowsze wydanie testowe to **v0.1.2** (Android ARM64), natomiast
> `Cargo.toml` deklaruje wersję pakietu **0.3.0** — te dwie numeracje nie są jeszcze
> ujednolicone. Domyślny rejestr (`registry/index.json`) jest na razie pusty, więc instalacja
> z rejestru zadziała dopiero po podpięciu własnego indeksu; instalacja z lokalnego archiwum
> i ze źródła Git działa niezależnie od rejestru.

## Co potrafi

- Instalacja pakietów z lokalnego archiwum `.tar.gz`, ze źródła Git i ze zdalnego rejestru
  (indeks JSON z nazwą, wersją semver, URL-em archiwum i sumą SHA-256).
- Rozwiązywanie zależności semver rekurencyjnie, z wykrywaniem cykli i planem instalacji
  (`cola plan`) przed wykonaniem.
- Instalacja transakcyjna: preflight wymagań systemowych, weryfikacja SHA-256 przed
  ekstrakcją i rollback nowo zainstalowanych pakietów przy błędzie.
- Kontrola reverse dependencies — `cola remove` odmawia usunięcia pakietu wymaganego
  przez inny zainstalowany pakiet.
- Lockfile `rdza.lock`: `cola lock` zapisuje dokładne wersje, `cola sync` instaluje
  dokładnie te wersje.
- Wiele rejestrów (`cola repo`), profile pakietów w TOML (`cola profile`), historia
  transakcji, cache archiwów, `cola outdated`, `cola check`, `cola freeze`, `cola doctor`.
- Podpisy indeksów rejestrów **Ed25519** z zarządzaniem zaufanymi kluczami (`cola key`)
  i trybem obowiązkowej weryfikacji (`require_signatures = true`).
- Opcjonalny transport pobierania przez lokalny proxy **Tor SOCKS5** (`cola transport-tor`),
  z zdalnym rozwiązywaniem DNS i włączoną weryfikacją TLS.
- Backend budowania **OdRdza** (deskryptory `.rdza`, `.rdz`, `.rsni`) oraz autodetekcja
  Cargo, CMake, Make, npm, Pythona i Gradle/Kotlina (`cola build`, `cola odcola ...`).
- Terminalowy interfejs w stylu aptitude (`cola tui`): przeglądanie, wyszukiwanie,
  instalacja i usuwanie z potwierdzeniem planu.
- Szyfrowanie plików w formacie **age** (`cola crypto encrypt/decrypt`), hasło bez echa,
  bez nadpisywania plików wyjściowych, uprawnienia `0600` na Unixie.
- Audyt toolchaina (`cola audit`, także `--json` dla CI) z modułami definiowanymi
  w `cola-modules.toml`.
- Rejestr 30 kierunkowych tras translacji między C, Node.js, Pythonem, Rustem, Kotlinem
  i Ruby (`cola translate routes/plan`) oraz jeden działający, eksperymentalny adapter
  **Python → Rust** o jawnie ograniczonym zakresie.
- Integracja z Maltego (transformy w `integrations/maltego/`).

Obsługiwane języki pakietów: Rust, Python, Node.js, Kotlin, C, Ruby i natywne binaria.
Aplikacje inne niż Rust deklarują w manifeście runtime i entrypoint, pakiety native —
dokładny target.

## Budowanie i testy

Wymagany Rust 1.85 lub nowszy (edition 2021).

```sh
cargo test
cargo build --release
./target/release/cola --help
```

Sprawdzenie jak w CI:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
```

Gotowa binarka testowa dla Androida ARM64 jest w `releases/v0.1.2/`
(wraz z archiwum `.tar.gz`, sumami SHA-256 i notatkami wydania).

## Szybki start

```sh
cola doctor                 # diagnostyka środowiska
cola search <TEKST>         # szukaj w rejestrze
cola plan <PAKIET>          # pokaż plan zależności przed instalacją
cola install <PAKIET[@WERSJA]|ŚCIEŻKA|GIT_URL>
cola list                   # zainstalowane pakiety
cola run <APLIKACJA> [ARGUMENTY...]
cola update                 # aktualizuj wszystkie (albo jeden: cola update <PAKIET>)
cola remove <PAKIET>
```

Instalacja domyślnie działa w `~/.rdza`; zmienna `COLA_HOME` zmienia prefiks.

## Polecenia

```sh
cola install <PAKIET[@WERSJA]|ŚCIEŻKA|GIT_URL>
cola remove <PAKIET>           # alias: uninstall
cola update [PAKIET]            # alias: upgrade
cola search <TEKST>
cola info <PAKIET>              # alias: show
cola list                       # alias: ls
cola refresh                    # pobierz aktualne metadane rejestru
cola plan <PAKIET[@WERSJA]>      # zależności i wymagania przed instalacją
cola repo list|add|remove       # wiele rejestrów
cola key list|add|remove        # zaufane klucze podpisów Ed25519
cola profile list|show|install <PLIK>
cola doctor                     # diagnostyka środowiska i spójności instalacji
cola lock                       # zapisz graf zależności do rdza.lock
cola sync                       # instaluj dokładne wersje z rdza.lock
cola history                    # historia transakcji
cola download <PAKIET[@WERSJA]>  # pobierz i zweryfikuj archiwum do cache, bez instalacji
cola outdated
cola check                      # zgodność wersji zależności zainstalowanych pakietów
cola freeze                     # zainstalowane pakiety jako nazwa==wersja
cola cache list
cola cache clean
cola run <APLIKACJA> [ARGUMENTY...]
cola registry
cola tui                        # alias: ui
cola build [--system odrdza]    # autodetekcja backendu budowania
cola odcola deps|configure|build|test|check|install|package|clean|rebuild
cola crypto encrypt <PLIK>
cola crypto decrypt <PLIK.age>
cola audit [--json] [--strict] [--run]
cola transport-tor on|off|status|test
cola translate routes
cola translate plan <ŹRÓDŁO> <CEL>
cola translate python2rust <wejscie.py> [wynik.rs]
```

## Manifest pakietu

Archiwum pakietu zawiera `rdza.toml`:

```toml
[package]
name = "my-app"
version = "1.0.0"
description = "Example app"
kind = "application"   # library | application | plugin | runtime
language = "rust"      # rust | python | node | nodejs | kotlin | c | ruby | native

[application]
bin = "my-app"
# aplikacje skryptowe: runtime = "python3", entrypoint = "src/main.py"
# binaria native:       target = "aarch64-linux-android", entrypoint = "bin/my-app"

[dependencies]
some-library = "^1.2"

[requirements]
tools = ["git", "cargo"]
runtimes = ["python3"]
libraries = ["openssl", "zlib"]
```

Przed instalacją COLA sprawdza programy w `PATH` i biblioteki przez `pkg-config`,
rozwiązuje zależności rekurencyjnie i wypisuje plan od najgłębszych zależności.
W TUI plan wymaga potwierdzenia. Przy błędzie transakcja usuwa nowe pakiety,
zostawiając wcześniejszy stan.

Profile pakietów to pliki TOML z zestawami do instalacji jako jedna transakcja:

```toml
name = "rust-dev"
description = "Rust development tools"
packages = ["rdza-core@^0.3", "odrdza-backend@^0.1"]
```

## Rejestr zdalny i podpisy

Domyślny indeks to `registry/index.json` w tym repozytorium (obecnie pusty).
Można go nadpisać zmienną `RDZA_REGISTRY` albo wpisem w `~/.rdza/config.toml`,
a dodatkowe rejestry dodawać przez `cola repo add`.

Każde wydanie w indeksie zawiera nazwę, wersję semver, URL archiwum i SHA-256;
suma jest sprawdzana przed ekstrakcją. Indeks może być podpisany Ed25519:

```sh
cola key add rdza-main <BASE64_PUBLIC_KEY>   # klucz publiczny: 32 bajty w Base64
```

```toml
# ~/.rdza/config.toml
require_signatures = true
```

Podpis liczony jest z kanonicznego JSON tablicy `packages`
(`serde_json::to_vec(packages)`). Bez `require_signatures` indeksy bez podpisu
są akceptowane z ostrzeżeniem; do użytku produkcyjnego włącz wymuszanie podpisów.

## Bezpieczeństwo

- SHA-256 każdego archiwum sprawdzane przed ekstrakcją.
- Ścieżki w archiwum walidowane; linki symboliczne i twarde odrzucane
  (ochrona przed path traversal).
- Podpisy indeksów Ed25519, lockfile z dokładnymi wersjami, transakcyjny rollback,
  kontrola reverse dependencies.
- Szyfrowanie plików age z hasłem bez echa i uprawnieniami `0600`.
- Transport Tor nie wyłącza weryfikacji TLS; COLA nie instaluje ani nie uruchamia
  Tora automatycznie i nie tuneluje zewnętrznych poleceń Git.

Czego jeszcze nie ma: podpisów poszczególnych archiwów, pinningu commita i weryfikacji
podpisu przy instalacjach Git, integracji z dpkg/rpm oraz graficznego sklepu.

## OdRdza — backend budowania

OdRdza to konfigurowalny backend budowania w stylu CMake/Make. Deskryptor
(`OdRdza.rdza`, także `.rdz` i `.rsni`) opisuje wymagane narzędzia, biblioteki systemowe
oraz sekwencje poleceń deps/configure/build/test/check/install/package/clean/rebuild.
Programy uruchamiane są bez powłoki, z osobnymi argumentami; pakiety systemowe
instaluje użytkownik menedżerem platformy — OdRdza ich nie instaluje automatycznie.
Szczegóły: [docs/odrdza.md](docs/odrdza.md).

Rust jest podstawowym językiem implementacji COLA, RDZA i OdRdza. Pozostałe języki
obsługuje warstwa integracji i migracji. Docelowy proces APK (kompilacja Rust pod ABI
Androida z NDK, JNI/NativeActivity, pakowanie, wyrównanie, podpis i weryfikacja
narzędziami Android SDK) jest kierunkiem architektury, nie gotową funkcją —
wymaga jeszcze kompletnego backendu, testów ABI, pakowania, podpisu i CI.

## Translacja języków

Rejestr obejmuje 30 kierunkowych tras między C, Node.js, Pythonem, Rustem, Kotlinem
i Ruby; każda trasa ma moduł `<źródło>2<cel>`. Sam rejestr nie oznacza działających
translatorów: trasa jest wspierana dopiero po dodaniu parsera, mapowania semantyki,
generatora, testów zgodności i CI. Biblioteki zewnętrzne integruje się najpierw przez
FFI/ABI, oficjalne bindingi lub WebAssembly, zamiast przepisywać je automatycznie.

Działa jeden eksperymentalny adapter **Python → Rust**: jeden plik z jedną typowaną
funkcją (`int` → `i64`, `bool` → `bool`), instrukcja `return`, ograniczone `if/else`,
literały, nazwy, nawiasy, minus jednoargumentowy i działania `+`, `-`, `*`.
Nieobsługiwana składnia jest jawnie odrzucana. Pythonowe `int` ma dowolną precyzję,
adapter mapuje je na `i64`, więc nie zachowuje obliczeń poza zakresem 64-bitowym.
Szczegóły: [docs/first-adapter.md](docs/first-adapter.md),
[docs/language-interop.md](docs/language-interop.md),
[translations/README.md](translations/README.md).

## Struktura repozytorium

```text
src/main.rs            rdzeń menedżera pakietów i CLI
src/build.rs           backendy budowania
src/odrdza.rs          backend OdRdza
src/crypto.rs          szyfrowanie plików age
src/audit.rs           audyt toolchaina (cola audit)
src/tui.rs             interfejs terminalowy
src/translations.rs    rejestr tras translacji
src/translation_ir.rs  reprezentacja pośrednia translacji
src/i18n.rs            internacjonalizacja
registry/index.json    domyślny indeks rejestru (obecnie pusty)
docs/                  dokumentacja modułów
translations/          porty językowe i rejestr tras
integrations/maltego/  transformy Maltego
releases/, dist/       binarki i notatki wydań testowych
scripts/               skrypty synchronizacji repozytoriów
```

## CI

- GitHub Actions (`.github/workflows/rdza-rust-ci.yml`): formatowanie, Clippy, testy,
  build release, walidacja na Chimera Linux i opcjonalny skan Nikto wyłącznie dla
  autoryzowanego celu stagingowego podanego ręcznie.
- GitLab CI (`.gitlab-ci.yml`): jeden job `testy-rdza` na push na `main`
  i merge requesty; bez auto-formatowania i bez pushowania z CI.

## Biblioteki

Zależności Rust deklaruje `Cargo.toml`, m.in.: `reqwest` (HTTPS, rustls, SOCKS),
`serde`/`serde_json`/`toml` (manifesty i indeks), `semver`, `flate2`/`tar` (archiwa),
`sha2` (SHA-256), `crossterm` (TUI), `base64`/`ed25519-dalek` (podpisy),
`age` i `rpassword` (szyfrowanie plików). COLA nie zastępuje Cargo — buduje
i zarządza pakietami aplikacji, a zależności bibliotek Rusta nadal rozwiązuje Cargo.

## Licencja

MIT — zobacz [LICENSE](LICENSE).

Autor: ArmaniJRK.
