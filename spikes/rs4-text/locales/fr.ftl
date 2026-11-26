files-saved = { $count ->
    [one] { $count } fichier enregistré dans { $folder }
    [many] { $count } de fichiers enregistrés dans { $folder }
   *[other] { $count } fichiers enregistrés dans { $folder }
}
welcome = Bienvenue, { $name } !
