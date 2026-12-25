# Changelog

Wszystkie istotne zmiany w projekcie RDZA są dokumentowane w tym pliku.

## [Unreleased]

### Added
- Polecenie `rdza doctor` diagnozujące wymagane narzędzia kompilacji, liblzma i opcjonalne runtime'y.
- Skrypt `scripts/termux-smoke.sh` do weryfikacji środowiska i testów bezpośrednio w Termux.

### Security / CI
- Przypięto akcje GitHub Actions do pełnych SHA commitów.

### Dodane
- Instalowanie lokalnych archiwów `.tar`, `.tar.gz`, `.tar.xz` i `.tar.zst`.
- Import pakietów `.deb` do prywatnego katalogu RDZA; obsługa metadanych Debian oraz archiwów danych gzip, xz i zstd.
- Limity pobierania, rozpakowywania, liczby wpisów archiwum i kopiowania lokalnych katalogów.
- Walidacja ścieżek archiwum i punktów wejścia aplikacji oraz odrzucanie dowiązań i specjalnych wpisów archiwum.
- Jawna zgoda `RDZA_ALLOW_PACKAGE_BUILD=1` przed uruchamianiem skryptów budowania Cargo z pakietów.

### Zmienione
- Rozszerzono zależności Rust o `xz2` i `zstd`.
- Wzmocniono obsługę pobierania HTTPS i tymczasowych katalogów instalacyjnych.
- Rozszerzono CI o pełne formatowanie workspace'u Rust, Clippy, testy i build release.

### Ograniczenia
- Import `.deb` nie zastępuje `dpkg`: nie instaluje plików do katalogów systemowych, nie uruchamia skryptów maintainerów i nie rozwiązuje zależności systemowych.
- Backend budowania projektów Python, Node.js, Kotlin i C nie jest jeszcze kompletny.
- Podpisy wydawców, pełny lockfile pakietów RDZA, transakcyjny rollback i pinning commitów Git pozostają do wdrożenia.
