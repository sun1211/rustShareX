files-saved = { $count ->
    [one] Сохранён { $count } файл в { $folder }
    [few] Сохранено { $count } файла в { $folder }
    [many] Сохранено { $count } файлов в { $folder }
   *[other] Сохранено { $count } файла в { $folder }
}
welcome = Добро пожаловать, { $name }!
