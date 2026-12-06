# LTSC-Convert
![LTSC-Convert](banner.png)
Prepares a **Windows 11 IoT Enterprise LTSC 2024 Evaluation** installation for
activation as the full edition, following the conversion guide the user chose.
A single small GUI exe, written in Rust with
[egui/eframe](https://github.com/emilk/egui).

Source: <https://github.com/manniyil/LTSC-Convert>

## What it does

1. Copies the 20 `IoTEnterpriseS` license files (`.xrm-ms`) into
   `C:\Windows\System32\spp\tokens\skus\IoTEnterpriseS`.
2. Runs `slmgr /rilc` to reinstall the license tokens.
3. Removes the evaluation key (`slmgr /upk`, `/ckms`, `/cpky`).
4. Installs Microsoft's public generic KMS client key for IoT Enterprise
   LTSC 2024 (`KBN8V-HFGQ4-MGXVD-347P6-PDQGT`, documented on
   learn.microsoft.com). It switches the edition from Evaluation to full;
   it cannot activate Windows by itself.
5. Starts the LicenseManager and Windows Update services.
6. Checks the resulting edition with `Dism /Online /Get-CurrentEdition`.

After that, you enter **your own purchased product key** in
Settings > System > Activation. This tool never asks for, reads, stores,
or logs any product key you own.

## What it needs

- Windows 11 IoT Enterprise LTSC 2024 **Evaluation** (it detects anything
  else and changes nothing).
- Administrator rights (UAC prompt on start).
- The license files from your downloaded `IoTEnterpriseS` package
  (see "Building" below). These are Microsoft's signed license tokens;
  Windows validates their signatures when they are installed.

## Building

1. Install Rust via [rustup](https://rustup.rs) and add the target:
   `rustup target add x86_64-pc-windows-gnu`
   (plus a MinGW-w64 GCC toolchain so the GNU target can link).
2. Get the `IoTEnterpriseS` folder (20 `.xrm-ms` files) from the license
   package you downloaded, and drop it at `assets/IoTEnterpriseS/`.
   It is gitignored on purpose: those files are Microsoft's, not part of
   this source tree. `build.rs` embeds them into the exe at compile time
   and fails the build with a clear message if they are missing.
3. `cargo build --release --target x86_64-pc-windows-gnu`

The finished exe is fully self-contained: no zip, no installer, nothing
else to copy. `res/` holds the UAC manifest (`requireAdministrator`) and
the app icon, already compiled into `res/app.res`; `res/app.rc` can
regenerate it (`rc.exe`, or `zig rc`).

## Notes

- The log is written next to the exe (falling back to the temp folder)
  and contains no keys.
- If a step fails, the tool stops and says which step and why; re-running
  is safe.

## License

Code: MIT (see LICENSE). The `.xrm-ms` license files are Microsoft
property and are **not** included in this repository.
