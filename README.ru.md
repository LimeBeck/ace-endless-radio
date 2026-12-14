# ACE Radio

[![Последняя версия](https://img.shields.io/github/v/release/LimeBeck/ace-endless-radio)](https://github.com/LimeBeck/ace-endless-radio/releases/latest)
[![Сборка и тесты Linux](https://github.com/LimeBeck/ace-endless-radio/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/LimeBeck/ace-endless-radio/actions/workflows/ci.yml)
[![Linux x86-64](https://img.shields.io/badge/Linux-x86--64-326994?logo=linux&logoColor=white)](#системные-требования)

[English](README.md) · [Скачать для Linux](https://github.com/LimeBeck/ace-endless-radio/releases/latest) · [Собрать из исходников](docs/development.ru.md)

Выберите волну и настроение. Пока вы слушаете эфир, [ACE Music V1 Flash](https://github.com/ACE-Music/ACE-Music-V1-Flash) создаёт музыку на вашем компьютере с Linux. Радио заранее готовит следующий трек и плавно сводит его с текущим.

https://github.com/user-attachments/assets/f24803fd-91e9-4d66-80ed-e5093dbee87f

*«Журавли над Янцзы» звучат на волне «Древний Китай» с настроением «Мечтательное».* [Послушать трек целиком](docs/cranes-over-the-yangtze.mp3?raw=1) · [Скачать видео](docs/ace-radio.mp4?raw=1)

## Что нового в 0.2.0

- [Готовьте до трёх треков вперёд](docs/player.ru.md#очередь-треков). Выберите **Настройки → Треков вперёд → 3** и дождитесь **3/3**. Теперь можно трижды переключить трек без ожидания генерации.
- [Ищите музыку в избранном и истории](docs/player.ru.md#поиск-и-фильтры) по названию, волне или темпу. Управляйте эфиром с помощью [медиаклавиш и таймера сна](docs/player.ru.md#таймер-сна-и-медиаклавиши).
- Нажмите **ACE Music**, чтобы [проверить модели, аудиовыход и скорость генерации](docs/player.ru.md#диагностика).

[Все изменения](CHANGELOG.ru.md) · [Как обновить AppImage](docs/player.ru.md#как-обновить-appimage)

## Системные требования

Для плеера нужен **Linux x86-64** с графическим рабочим столом и аудиовыходом. Для генерации музыки отдельно установите ACE Music V1 Flash. Под модели понадобится около **13 ГБ** на диске и дополнительное место под среду запуска и записи. Рекомендуем совместимую видеокарту NVIDIA или AMD. В [руководстве ACE Music](https://github.com/ACE-Music/ACE-Music-V1-Flash/blob/main/docs/INSTALL.md) описаны варианты для видеокарт с 8 ГБ видеопамяти и для процессора.

## Как начать слушать

1. [Установите ACE Music V1 Flash](https://github.com/ACE-Music/ACE-Music-V1-Flash#readme) и дождитесь загрузки моделей. В AppImage входит только плеер.
2. Скачайте [ACE-Radio-x86_64.AppImage](https://github.com/LimeBeck/ace-endless-radio/releases/latest/download/ACE-Radio-x86_64.AppImage) и выполните в папке загрузки две команды.

   ```sh
   chmod +x ACE-Radio-x86_64.AppImage
   ./ACE-Radio-x86_64.AppImage
   ```

3. Выберите одно из шести настроений, затем нажмите на карточку любой из 28 тематических волн. Первый трек может готовиться дольше, пока загружаются модели.

В разделе **Настройки → Язык интерфейса** можно выбрать русский или английский. Нажмите на сердце, чтобы добавить трек в избранное. Радио учтёт его звучание при создании новой музыки. Стрелка вниз сохраняет запись в MP3, FLAC или WAV.

По умолчанию звучит инструментальная музыка. Для песен с вокалом [подключите локальную текстовую модель](docs/models.ru.md) через Ollama или llama.cpp.

## Как создаётся трек

```mermaid
flowchart TD
    Station["Волна и настроение"] --> Mix["Выбор темпа, инструмента и ритма"]
    Likes["Лайки, если включены"] -.-> Mix
    Mix -->|Только для песен| Lyrics["Локальная модель пишет текст и название"]
    Mix --> Prompt["Музыкальный промпт от модели или из каталога"]
    Lyrics -->|Текст| ACE["ACE Music V1 Flash создаёт и передаёт звук"]
    Prompt --> ACE
    ACE -->|В буфере 8 секунд| Play["Начало эфира или плавный переход"]
    ACE -->|Генерация завершена| Next["Подготовка трека, если в очереди есть место"]
```

Для песен модель сначала пишет текст, а затем отдельно описывает музыку. При повторном прослушивании звучит исходная запись.

## Документация

- [Плеер](docs/player.ru.md) — волны, горячие клавиши, живые обложки, экспорт и хранение записей
- [Локальные модели](docs/models.ru.md) — вокал, тексты, перевод и персонализация
- [Разработка](docs/development.ru.md) — сборка, тесты, добавление волн и выпуск релизов
