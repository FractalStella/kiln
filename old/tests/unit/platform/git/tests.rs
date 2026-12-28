use super::*;

#[test]
fn install_command_follows_the_distribution() {
    assert_eq!(install_command_for("NAME=\"CachyOS Linux\"\nID=cachyos\nID_LIKE=arch\n"), Some("sudo pacman -S git"));
    assert_eq!(install_command_for("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n"), Some("sudo apt install git"));
    assert_eq!(install_command_for("ID=fedora\n"), Some("sudo dnf install git"));
    assert_eq!(install_command_for("ID=nixos\n"), None);
}
