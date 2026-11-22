# DestinationSettingsPageBuilder (code-built pages)

Generated from `$ORIG/ShareX.UploadersLib/Presentation/DestinationSettings/DestinationSettingsPageBuilder.cs`: every builder call that carries a user-visible string, with strings resolved to English.

#### BuildPage

- `remoteStorageBrowser = Button("Remote Storage Browser...",`
- `cards.Add(Card("Settings", simpleEditors.ToArray()));`
- `cards.Add(Card("Settings",`
- `Hint("This destination does not require additional configuration.")));`

#### BuildAmazonS3Cards

- `yield return Card("Settings",`

#### BuildImgFishCard

- `return Card("Settings",`

#### BuildImgurAlbumsCard

- `Button refresh = Button("Refresh albums", async () =>`
- `status.Text = "Connect an Imgur account first";`
- `return Card("Albums",`
- `Row("Upload to album:", album),`
- `Row("Status:", status), ButtonRow(refresh));`

#### BuildPhotobucketAlbumsCard

- `status.Text = "Connect a Photobucket account first";`
- `Button add = Button("Add path", () =>`
- `Button remove = Button("Remove", () =>`
- `Button refresh = Button("Refresh", Reload);`
- `return Card("Albums",`
- `Row("Album path:", albumPath), list,`
- `ButtonRow(add, remove, refresh), Row("Status:", status));`

#### BuildOneDriveFolderCard


#### BuildBoxFolderCard


#### BuildMegaFolderTreeCard

- `return Card("Upload folder",`
- `Row("Selected folder:", selectedStatus), tree);`
- `TextBlock selectedStatus = Hint(getName(getSelected()) ?? "Root folder");`
- `TextBlock browseStatus = Hint("Select Refresh to load folders");`
- `selectedStatus.Text = getName(selected) ?? "Unnamed folder";`
- `Button refresh = Button("Refresh", () => LoadAsync(currentFolder));`
- `Button open = Button("Open folder", async () =>`
- `Button back = Button("Back", async () =>`
- `Button rootButton = Button("Root", async () =>`
- `selectedStatus.Text = getName(root) ?? "Root folder";`
- `return Card("Upload folder",`
- `Row("Selected folder:", selectedStatus), list,`
- `Row("Browser status:", browseStatus));`
- `Header = string.Format("Edit {0}", label),`
- `return Hint("Not configured");`

#### BuildListEditor

- `Button add = Button("Add", () =>`
- `Button duplicate = Button("Duplicate", () =>`
- `Button remove = Button("Remove", () =>`
