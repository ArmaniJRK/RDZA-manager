# Changelog

Wszystkie istotne zmiany w projekcie RDZA są dokumentowane w tym pliku.

## [Unreleased]

### Added
- `rdza build` i `rdza clean` z backendami Cargo, CMake, Make, npm, Python, Gradle i Kotlin CLI.
- Import portów komunikatora Kotlin/JVM i Node.js jako oddzielnych pakietów w `packages/`, wraz z oryginalnymi testami.
- Przenośne IR v1 i działającą ścieżkę translacji Python → JavaScript wraz z testami.
- Rozszerzenie `rdza doctor` o wykrywanie npm i kotlinc.
- Dokumentację podsystemu budowania, pakietów językowych i ograniczeń translacji.

### Security / CI
- Czyszczenie katalogów build/dist odrzuca dowiązania symboliczne i ścieżki poza katalogiem projektu.

### Limitations
- Porty językowe są niezależnymi pakietami aplikacji, nie zależnościami rdzenia RDZA.
- Nie deklarujemy jeszcze translacji Kotlin/Node/Rust/C w innych kierunkach niż zaimplementowany Python → JavaScript.
