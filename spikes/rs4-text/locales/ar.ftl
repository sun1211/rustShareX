files-saved = { $count ->
    [zero] لم يُحفظ أي ملف في { $folder }
    [one] تم حفظ ملف واحد في { $folder }
    [two] تم حفظ ملفين في { $folder }
    [few] تم حفظ { $count } ملفات في { $folder }
    [many] تم حفظ { $count } ملفًا في { $folder }
   *[other] تم حفظ { $count } ملف في { $folder }
}
welcome = مرحبًا، { $name }!
