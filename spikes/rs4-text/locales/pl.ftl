files-saved = { $count ->
    [one] Zapisano { $count } plik w { $folder }
    [few] Zapisano { $count } pliki w { $folder }
    [many] Zapisano { $count } plików w { $folder }
   *[other] Zapisano { $count } pliku w { $folder }
}
welcome = Witaj, { $name }!
