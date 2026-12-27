# Yukon 1.0 · Проверка оригиналов

[К дизайн-гайду](README.md) · [Реестр](reference.json)

В репозитории лежат 20 обзорных листов. Для точного сравнения нужны исходные PNG, которые хранятся в отдельных архивах. Сохраните четыре ZIP рядом в одном каталоге. Перепакованный ZIP может отличаться от исходного, даже когда сами кадры совпадают.

## Проверка без распаковки

Перейдите в каталог с `reference.json` и `screens/`. Замените путь в первой строке путём к каталогу архивов. Понадобится Python 3. Команда читает файлы и останавливается при первом несовпадении. Она проверяет целостность оригиналов. Совпадение браузера с макетами проверяют отдельно по разделу 08.

```sh
python3 - "/path/to/archives" <<'PY'
import hashlib, json, struct, sys, zipfile
from pathlib import Path

root = Path(sys.argv[1])
data = json.loads(Path('reference.json').read_text(encoding='utf-8'))

def check(value, name):
    if not value:
        raise SystemExit('Mismatch: ' + name)

def digest(blob):
    return hashlib.sha256(blob).hexdigest()

for name, expected in data['archives'].items():
    path = root / name
    check(path.stat().st_size == expected['bytes'], name)
    check(digest(path.read_bytes()) == expected['sha256'], name)

with zipfile.ZipFile(root / 'Yukon-Themes-Source.zip') as source:
    for name, expected in data['sources'].items():
        check(digest(source.read('Yukon-Themes/' + name)) == expected, name)

frames = {}
for scene in data['scenes']:
    sheet = Path(scene['sheet'])
    check(digest(sheet.read_bytes()) == scene['sheetSha256'], str(sheet))
    expected = {(k, m) for k in data['themes'] for m in ('light', 'dark')}
    check({(f['theme'], f['tone']) for f in scene['frames']} == expected, scene['id'])
    for f in scene['frames']:
        check(f['path'] not in frames, f['path'])
        check(f['pixels'] == [v * data['scale'] for v in scene['viewport']], f['path'])
        frames[f['path']] = f
check(len(frames) == 120 and len(data['scenes']) == 20, 'frame count')

for key, theme in data['themes'].items():
    with zipfile.ZipFile(root / theme['archive']) as archive:
        names = sorted(n for n in archive.namelist() if n.endswith('.png'))
        check(names == sorted(p for p in frames if frames[p]['theme'] == key), key)
        for name in names:
            blob = archive.read(name)
            check(digest(blob) == frames[name]['sha256'], name)
            check(list(struct.unpack('>II', blob[16:24])) == frames[name]['pixels'], name)
print('OK', len(frames), 'PNG,', len(data['scenes']), 'sheets,', len(data['sources']), 'sources')
PY
```

## Повторная отрисовка

Распакуйте `Yukon-Themes-Source.zip` в отдельную рабочую папку на macOS со Swift и нужным SDK. Внутри `Yukon-Themes/` можно собрать выбранные сцены.

```sh
bash draw-all.sh canoe-light-page canoe-dark-search canoe-dark-narrow
```

Без аргументов скрипт рисует всю подборку. Результат пишется в `render/`. Версии ОС, шрифтов и системных материалов могут изменить пиксели. Повторная отрисовка помогает понять расположение элементов. Оригиналы из трёх архивов продолжают служить эталоном.

## Проверка на macOS

В [отчёте по сборкам №13755 и №13753](../../scripts/verification/STABILITY.md#интерфейс) указано, какие кадры сняты в окне браузера, какие получены из отдельной сцены GPUI и где остались расхождения. На каждую из шести комбинаций темы и режима приходится 19 настольных сцен. Сравнивайте с утверждённым PNG и отдельно с предыдущей сборкой.

Снимайте сайт и всплывающие панели после загрузки изображений. При смене размера дождитесь окончания анимации и проверьте размер кадра без масштабирования. В истории выделите вторую и четвёртую строки. Для разрешений проверьте реальное состояние сайта и границы окна. Не заменяйте видимый адрес или значок безопасности ради сходства с макетом. Для PDF фиксируйте размер исходной страницы, масштаб и выбранную страницу. Повторите проверку с широким документом. Диалог установки из теста GPUI помечайте отдельно от установки пакета из магазина.

## Карточка проверки сборки

Сохраните в отчёте идентификатор из `frames[].id`, коммит, ОС, размеры, масштаб, тип движка, профиль тестовых данных и результат. Приложите исходный кадр, снимок и карту разницы. Пример имени папки — `canoe-dark-search/<commit>/`. Для каждого отклонения укажите область, размер в логических единицах, ожидаемое и фактическое поведение. Отдельно отметьте, проверены ли клавиатура, взаимодействие с сайтом и переключение цветовой схемы.
