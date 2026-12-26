export type WindowsArch = "x64" | "arm64";
export type LinuxArch = "x64" | "arm64";
export const windowsInstaller = (version: string, arch: WindowsArch) => `Yukon-${version}-windows-${arch}-setup.exe`;
export const linuxTarball = (version: string, arch: LinuxArch = "x64") => `Yukon-${version}-linux-${arch}.tar.xz`;
export const macDmg = (version: string, intel = false) => `Yukon-${version}${intel ? "-x86_64" : ""}.dmg`;
