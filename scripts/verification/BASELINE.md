# Исходные замеры Yukon на macOS arm64

Протокол для [задачи 13](../../ROADMAP.md). Первый полный замер после внедрения трёх тем приведён в [отчёте №13753](STABILITY.md#запуск-и-простой). Для задачи 53 сохраняйте исходный отчёт и параметры каждой сборки. Замера до редизайна в том же окружении пока нет.

## Условия

Из корня репозитория используйте Node.js 24 для arm64 и инструменты Xcode со `swiftc`. Нужна отдельная сборка `build/Yukon.app` с совместимым YukonCore. Для другого каталога заранее задайте `YUKON_BUILD_DIR`. Для движка с меткой `local` сначала подтвердите соответствие версии исходникам. Сравнивайте сборки с одинаковым профилем Rust, параметрами подписи и оптимизации.

Подключите питание, выключите энергосбережение, оставьте экран включённым. Дождитесь завершения сборок и других замеров. Проверьте свободное место на томе домашнего каталога для копии приложения и временных профилей, особенно при сборке на другом диске.

## Прогон

[Core Browser Vitals](../benchmarks/desktop/vitals.mjs) в режиме `dev` с явным `--browser` выбирает только Yukon. Режим теста не меняет профиль сборки. Сценарий клонирует приложение, создаёт временные `HOME`, `CFFIXED_USER_HOME` и `YUKON_DATA_DIR` и использует `YUKON_BACKGROUND=1` и `--use-mock-keychain`. Тестовые страницы и DevTools требуют доступа к loopback. Не отвечайте на системные запросы разрешений.

Сначала проверьте локальные страницы. Успешный `--dry-run` подтверждает работу тестового сервера и разбор параметров. Он не открывает приложение и не проверяет его наличие.

```sh
node scripts/benchmarks/desktop/vitals.mjs --mode dev \
  --browser "yukon=${YUKON_BUILD_DIR:-build}/Yukon.app" \
  --rounds 3 --settle 20 --idle 30 --power --dry-run
```

После успешной проверки запустите три последовательных раунда. Каждый вызов сохраняет отдельный отчёт.

```sh
(
  set -eu
  umask 077
  test "$(node -p 'process.platform + "-" + process.arch')" = darwin-arm64
  app="${YUKON_BUILD_DIR:-build}/Yukon.app"
  engine="$app/Contents/Frameworks/Chromium Framework.framework/Chromium Framework"
  test -x "$app/Contents/MacOS/yukon"
  test -x "$engine"
  lipo "$app/Contents/MacOS/yukon" -verify_arch arm64
  lipo "$engine" -verify_arch arm64
  match=$(plutil -extract YukonEngineMatch raw -o - "$app/Contents/Info.plist")
  case "$match" in
    exact) ;;
    local)
      receipt="${YUKON_BUILD_DIR:-build}/Yukon-build.json"
      test "$(plutil -extract engineKey raw -o - "$receipt")" = "$(engine/engine-key.sh --platform macos HEAD)"
      test "$(plutil -extract embeddedEngineSha256 raw -o - "$receipt")" = "$(shasum -a 256 "$engine" | cut -c1-64)"
      ;;
    *) echo "Проверьте версию YukonCore ($match)" >&2; exit 1 ;;
  esac
  out=$(mktemp -d "$HOME/.yb.XXXXXX")
  echo "$out"
  test "$(printf %s "$out/.v-XXXXXX/yukon/restore/data/YukonControl.sock" | wc -c)" -le 100
  {
    date -u
    git rev-parse HEAD
    sw_vers
    sysctl -n hw.model
    node --version
    pmset -g batt
    echo "YukonEngineMatch=$match"
    shasum -a 256 "$app/Contents/MacOS/yukon" "$engine"
  } > "$out/host.txt"
  node scripts/benchmarks/desktop/vitals.mjs --mode dev --browser "yukon=$app" \
    --rounds 3 --settle 20 --idle 30 --power --out "$out"
)
```

## Что сохранить

В напечатанном каталоге оставьте `host.txt`, `vitals.json` и `vitals.md`. Добавьте к ним команду сборки. Для каждой строки запишите медиану, диапазон и число успешных раундов.

| Показатель | Поля отчёта | Условия |
|---|---|---|
| Запуск | `restoredTabFcp`, `linkClickFcp` | От вызова `open` до первой отрисовки содержимого восстановленной страницы и страницы внешней ссылки, мс |
| Вкладка | `newTabFcp` | Медиана 19 открытий через DevTools до первой отрисовки содержимого, мс |
| Память | `oneTab`, `twentyTabs`, `afterClose` | Сумма физической памяти процессов в МиБ при 1 и 20 вкладках и через 30 секунд после возврата к одной |
| CPU | `idleCpuPct`, `idleWakeupsPerSec` | Суммарная нагрузка процессов в процентах одного ядра и пробуждения в секунду для 20 вкладок |
| Энергопотребление | `powerMw` | Средняя мощность процессов по счётчикам macOS за 30 секунд простоя после 20 секунд ожидания, мВт |

Адресная строка проверяется в отдельном экземпляре с собственной копией исходного профиля. Это исключает влияние её состояния после Escape на открытие 19 вкладок и замер простоя. В поле `focusAfterEscape` сохраняется результат ожидания фокуса в течение 3 с. Если открытие не удалось измерить, поле отсутствует и в отчёт добавляется предупреждение. Пропуск в этой серии оставляет проверку адресной строки открытой.

Принимайте замер при коде выхода 0, `valid: true`, трёх значениях для каждой нужной строки и стабильном наборе процессов во время простоя. Проверьте `warnings`. При смене процессов или пропусках сохраните неполный отчёт и повторите прогон после выяснения причины. Пропуск не означает ноль. Мощность процессов не показывает расход батареи всего Mac.
