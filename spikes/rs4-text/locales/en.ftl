files-saved = { $count ->
    [one] { $count } file saved to { $folder }
   *[other] { $count } files saved to { $folder }
}
welcome = Welcome, { $name }!
only-in-en = This key exists only in English
