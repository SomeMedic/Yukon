# Расширения из Chrome Web Store на macOS

Сценарий проверяет работу оригинальных пакетов CRX3 в скрытой копии Yukon. Каждый пакет устанавливается во временном профиле через локальный плагин и штатный запрос разрешений. Для теста автоматизированы оба подтверждения. Сценарий использует тестовую Связку ключей и локальную страницу. Прокси отклоняет внешние HTTP-запросы и туннели CONNECT. Внешнее разрешение имён и QUIC отключены.

| Расширение | После установки и перезапуска | После удаления и перезапуска |
| --- | --- | --- |
| [Dark Reader 4.9.138](https://chromewebstore.google.com/detail/dark-reader/eimadpbcbfnmbkopoojfekhnkhdbieeh) | Фон меняется с белого на `rgb(24, 26, 27)`, активен режим `dynamic` | Белый фон, метка Dark Reader исчезла |
| [Vimium 2.4.2](https://chromewebstore.google.com/detail/vimium/dbepggeogbaibhgnhhndojpepiihcmeb) | Клавиша J прокручивает страницу вниз | После J прокрутка остаётся на нуле |
| [Bitwarden 2026.11.2](https://chromewebstore.google.com/detail/bitwarden-password-manage/nngceckbapebfimnlniiiahkandclblb) | ⌘⇧Y открывает окно Bitwarden. Проверяются идентификатор расширения, заголовок, кнопки входа и регистрации | У расширения нет активных страниц и фоновых процессов в DevTools |

Состояние после удаления также сверяется со списком расширений Yukon и исходным профилем до установки. Вход в аккаунт, автозаполнение, обмен с настольным приложением и установка кнопкой на витрине магазина в эту проверку не входят.

## Повторный прогон

Нужны Node.js 24 и локальная тестовая сборка с YukonCore. Для загрузки пакетов используется сервер Google. Google получает IP-адрес клиента, идентификаторы расширений и версию Chromium. Выполняйте из корня репозитория на Mac с APFS.

```sh
(
  set -eu
  umask 077
  node --test scripts/verification/store-apps.test.mjs
  run=$(mktemp -d "$HOME/.yu-packages-XXXXXX")
  trap 'rm -rf "$run"' EXIT
  for id in eimadpbcbfnmbkopoojfekhnkhdbieeh dbepggeogbaibhgnhhndojpepiihcmeb nngceckbapebfimnlniiiahkandclblb
  do
    curl -q --proto '=https' --proto-redir '=https' -fsSL --max-time 120 -o "$run/$id.crx" \
      "https://clients2.google.com/service/update2/crx?response=redirect&prodversion=159.0.8154.112&acceptformat=crx2,crx3&x=id%3D${id}%26installsource%3Dondemand%26uc"
  done
  cp -cR build/Yukon.app "$run/Yukon.app"
  YUKON_BUILD_DIR="$run" node scripts/verification/store-apps.mjs --run "$run"
)
```

Сценарий сверяет SHA-256 до установки. Если Google выдаёт другой пакет, сначала проверьте издателя, версию и разрешения, затем обновите контрольную сумму и повторите прогон. В репозитории и в сборке пакеты не хранятся. В отчёте `denied` считает отклонённые запросы всей тестовой копии, включая фоновые обращения браузера.
