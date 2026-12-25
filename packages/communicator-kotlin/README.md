# Communicator Kotlin package

Vendored Kotlin/JVM core from [dyskretny-komunikator](https://github.com/ArmaniJRK/dyskretny-komunikator/tree/main/kotlin).

This is a standalone RDZA application package. It does not include Android resources or app-specific build configuration.

Requirements: JDK 17+ and `kotlinc` on PATH.

```sh
sh build.sh
sh run-tests.sh
java -Dfile.encoding=UTF-8 -jar build/komunikator-kotlin.jar ksiazka
```

RDZA integration:

```sh
rdza doctor
rdza build --dir packages/communicator-kotlin
rdza run communicator-kotlin ksiazka
```

The upstream README is retained as `README.upstream.md`. The build wrapper is invoked through `sh`, so a checkout that does not preserve executable file modes still works.
