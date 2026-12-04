# Bad Boy Budget

<img src="assets/logo/odi-mark.svg" alt="Odi" width="96">

A desktop app for a household budget: accounts in several currencies, income, expenses, transfers, refunds, budget plans, loan accounts, properties with bills control, and a dashboard. All data stays on your computer. There is no cloud and no user account. The app is in Polish and English. The logo is Odi, a Jack Russell terrier in sunglasses.

Aplikacja do budżetu domowego: konta w wielu walutach, przychody, wydatki, przelewy, zwroty, plan budżetu, konta pożyczek, nieruchomości z kontrolą rachunków oraz panel z analizami. Dane zostają na Twoim komputerze. Nie ma chmury ani konta użytkownika. Aplikacja działa po polsku i po angielsku.

- [Instalacja (PL)](#instalacja-pl)
- [Installation (EN)](#installation-en)
- [Dla deweloperów / For developers](#dla-deweloperów--for-developers)

---

## Instalacja (PL)

Pliki instalacyjne są na stronie **Releases** tego repozytorium: https://github.com/Drateffka/home-budget/releases. Otwórz najnowszą wersję i w sekcji "Assets" pobierz plik dla swojego systemu.

### Windows

1. Pobierz **`Bad Boy Budget_<wersja>_x64-setup.exe`** (zalecany; np. `Bad Boy Budget_0.2.0_x64-setup.exe`).
   - Dla administratorów są też pliki MSI, po jednym na język: `Bad Boy Budget_<wersja>_x64_pl-PL.msi` i `Bad Boy Budget_<wersja>_x64_en-US.msi`.
2. Aplikacja nie jest podpisana cyfrowo, więc przeglądarka i Windows ostrzegają przed plikiem. Na laptopie, na którym to sprawdziliśmy, zadziałało tak:
   - **Edge:** jeśli pobieranie zostało zablokowane, najedź na plik na liście pobranych, kliknij **"..."** (więcej akcji), wybierz **"Zachowaj"**, potem **"Pokaż więcej"** i **"Zachowaj mimo to"**.
   - **Odblokowanie pliku:** w Eksploratorze plików kliknij pobrany plik prawym przyciskiem > **Właściwości**. Na karcie **Ogólne**, na dole przy "Zabezpieczenia", zaznacz **"Odblokuj"** i kliknij **OK**.
3. Uruchom pobrany plik. Po odblokowaniu instalator startuje bez okna SmartScreen. Wybierz język instalatora (polski lub angielski) i przejdź przez kolejne kroki.
   - Jeśli mimo to pojawi się okno "System Windows ochronił ten komputer", kliknij **"Więcej informacji"**, a potem **"Uruchom mimo to"**.
4. Uruchom Bad Boy Budget z menu Start.

Nic więcej nie trzeba instalować. Silnik okna (WebView2) jest w Windows 10/11, a gdy go brakuje, instalator go pobierze.

### macOS (jeszcze nie sprawdzone)

Wersja na Maca jest budowana automatycznie, ale nie była jeszcze testowana na prawdziwym Macu. Jeśli coś nie zadziała, daj znać.

1. Pobierz plik **`.dmg`** (np. `Bad Boy Budget_<wersja>_universal.dmg`; dokładna nazwa może się różnić). Działa na Macach z procesorem Apple i Intel.
2. Otwórz plik `.dmg` i przeciągnij Bad Boy Budget do folderu **Programy** (Applications).
3. Uruchom aplikację z folderu Programy. Aplikacja nie jest podpisana, więc macOS (Gatekeeper) za pierwszym razem ją zablokuje.
4. Otwórz **Ustawienia systemowe > Prywatność i ochrona**, przewiń w dół i kliknij **"Otwórz mimo to"**, potem potwierdź. Na starszych wersjach macOS działa też: prawy przycisk myszy na aplikacji > **Otwórz** > **Otwórz**. Trzeba to zrobić tylko raz.
5. macOS może zapytać, czy aplikacja może korzystać z folderu Dokumenty. Zgódź się, bo tam trafiają kopie zapasowe i eksporty.

### Aktualizacja do nowej wersji

1. Pobierz nową wersję tak jak przy instalacji.
2. Zainstaluj ją na starej wersji, bez odinstalowywania. Dane, profile i kopie zapasowe zostają.
3. Na Windows użyj tego samego typu instalatora co wcześniej (`.exe` albo `.msi`), inaczej Windows pokaże dwie instalacje. Na Macu zastąp aplikację w folderze Programy nową.

Gdy nowa wersja zmienia bazę danych (tak jest w 0.2.0), aplikacja przy pierwszym otwarciu profilu, w którym są transakcje, najpierw robi jego kopię zapasową, a potem aktualizuje dane. Przy przejściu z wersji 0.0.2 dotychczasowe dane i kopie zapasowe przenoszą się automatycznie do pierwszego profilu. Przed każdą aktualizacją warto zrobić kopię zapasową (Ustawienia > Kopie zapasowe > "Zrób kopię teraz").

### Gdzie są dane i kopie zapasowe

| Co | Windows | macOS |
|---|---|---|
| Dane aplikacji (lista profili `profiles.json`, baza każdego profilu `profiles\<id profilu>\budget.db`) | `%APPDATA%\com.badboybudget.app\` | `~/Library/Application Support/com.badboybudget.app/` |
| Kopie zapasowe | `Dokumenty\Bad Boy Budget\backups\<id profilu>\` | `~/Documents/Bad Boy Budget/backups/<id profilu>/` |
| Eksporty CSV i domyślny folder eksportu profilu | `Dokumenty\Bad Boy Budget\export\<id profilu>\` | `~/Documents/Bad Boy Budget/export/<id profilu>/` |

- Kopie trafiają zawsze do tego folderu; nie da się go zmienić w aplikacji. Aplikacja trzyma 30 najnowszych kopii. Jeśli chcesz mieć kopie także w chmurze (np. OneDrive), skopiuj ten folder lub włącz w OneDrive kopię folderu Dokumenty.
- Eksport profilu to jeden plik `.bbb`. Zapisujesz go tam, gdzie wybierzesz, a na innym komputerze importujesz go jako nowy profil.
- Dane nie są szyfrowane. Chroni je konto użytkownika w systemie i szyfrowanie dysku (np. BitLocker, FileVault).

### Odinstalowanie

Windows:

1. Otwórz **Ustawienia > Aplikacje > Zainstalowane aplikacje**, znajdź Bad Boy Budget i wybierz **Odinstaluj** (albo uruchom deinstalator z folderu aplikacji).
2. Instalator `.exe` ma w deinstalatorze pole **"Usuń dane aplikacji"**. Zaznacz je tylko wtedy, gdy chcesz trwale usunąć profile i bazy danych. Bez zaznaczenia dane zostają i wrócą po ponownej instalacji. Deinstalator MSI nie ma tej opcji; dane możesz wtedy usunąć ręcznie z `%APPDATA%\com.badboybudget.app\`.

macOS:

1. Zamknij aplikację i przeciągnij Bad Boy Budget z folderu Programy do Kosza.
2. Jeśli chcesz usunąć także dane, usuń folder `~/Library/Application Support/com.badboybudget.app/` (w Finderze: Idź > Idź do folderu).

Kopie zapasowe i eksporty w folderze `Dokumenty\Bad Boy Budget` (oraz starsze kopie w folderze wybranym w wersji 0.0.3) **nie są usuwane** automatycznie. Usuń je ręcznie, jeśli nie są już potrzebne.

---

## Installation (EN)

The installers are on the **Releases** page of this repository: https://github.com/Drateffka/home-budget/releases. Open the latest version and download the file for your system from "Assets".

### Windows

1. Download **`Bad Boy Budget_<version>_x64-setup.exe`** (recommended; for example `Bad Boy Budget_0.2.0_x64-setup.exe`).
   - For administrators there are also MSI files, one per language: `Bad Boy Budget_<version>_x64_pl-PL.msi` and `Bad Boy Budget_<version>_x64_en-US.msi`.
2. The app is not code-signed, so the browser and Windows warn about the file. On the laptop where we checked it, this worked:
   - **Edge:** if the download is blocked, hover over the file in the downloads list, click **"..."** (more actions), choose **"Keep"**, then **"Show more"** and **"Keep anyway"**.
   - **Unblock the file:** in File Explorer right-click the downloaded file > **Properties**. On the **General** tab, at the bottom next to "Security", tick **"Unblock"** and click **OK**.
3. Run the downloaded file. Once unblocked, the setup starts without a SmartScreen window. Choose the installer language (Polish or English) and follow the steps.
   - If "Windows protected your PC" still appears, click **"More info"**, then **"Run anyway"**.
4. Start Bad Boy Budget from the Start menu.

Nothing else needs to be installed. The window engine (WebView2) is part of Windows 10/11, and the installer downloads it if it is missing.

### macOS (not yet verified)

The Mac version is built automatically, but it has not been tested on a real Mac yet. If something does not work, please report it.

1. Download the **`.dmg`** file (for example `Bad Boy Budget_<version>_universal.dmg`; the exact name may differ). It runs on Apple silicon and Intel Macs.
2. Open the `.dmg` and drag Bad Boy Budget into the **Applications** folder.
3. Start the app from Applications. The app is not signed, so macOS (Gatekeeper) blocks it the first time.
4. Open **System Settings > Privacy & Security**, scroll down and click **"Open Anyway"**, then confirm. On older macOS versions you can also right-click the app > **Open** > **Open**. This is needed only once.
5. macOS may ask whether the app can access the Documents folder. Allow it, because backups and exports are saved there.

### Upgrading to a new version

1. Download the new version as for a first install.
2. Install it over the old version, without uninstalling. Your data, profiles and backups are kept.
3. On Windows, use the same installer type as before (`.exe` or `.msi`), otherwise Windows lists two installations. On a Mac, replace the app in Applications with the new one.

When a new version changes the database (0.2.0 does), the app first backs up each profile that has transactions when you open it for the first time, and then updates its data. When upgrading from version 0.0.2, the existing data and backups move automatically into the first profile. Making a backup before each upgrade is a good idea (Settings > Backups > "Back up now").

### Where the data and backups are

| What | Windows | macOS |
|---|---|---|
| App data (profile list `profiles.json`, one database per profile `profiles\<profile id>\budget.db`) | `%APPDATA%\com.badboybudget.app\` | `~/Library/Application Support/com.badboybudget.app/` |
| Backups | `Documents\Bad Boy Budget\backups\<profile id>\` | `~/Documents/Bad Boy Budget/backups/<profile id>/` |
| CSV exports and the default folder for profile export | `Documents\Bad Boy Budget\export\<profile id>\` | `~/Documents/Bad Boy Budget/export/<profile id>/` |

- Backups always go to this folder; it cannot be changed in the app. The app keeps the 30 newest backups. To keep copies in the cloud as well (for example OneDrive), copy this folder or let OneDrive back up your Documents folder.
- A profile export is a single `.bbb` file. You save it where you like, and on another computer you import it as a new profile.
- The data is not encrypted. It is protected by your operating-system account and disk encryption (for example BitLocker or FileVault).

### Uninstalling

Windows:

1. Open **Settings > Apps > Installed apps**, find Bad Boy Budget and choose **Uninstall** (or run the uninstaller from the app folder).
2. The `.exe` installer's uninstaller has a **"Delete the application data"** checkbox. Tick it only if you want to remove the profiles and databases for good. Without it the data stays and comes back after a reinstall. The MSI uninstaller has no such option; you can delete `%APPDATA%\com.badboybudget.app\` by hand.

macOS:

1. Quit the app and drag Bad Boy Budget from Applications to the Trash.
2. To remove the data as well, delete `~/Library/Application Support/com.badboybudget.app/` (in Finder: Go > Go to Folder).

Backups and exports in `Documents\Bad Boy Budget` (and older backups in a folder chosen in version 0.0.3) are **not removed** automatically. Delete them by hand when you no longer need them.

---

## Dla deweloperów / For developers

Stack, development commands, project layout, releases, build requirements and the documentation index: [docs/development.md](docs/development.md).
