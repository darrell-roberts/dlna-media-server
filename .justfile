# Assumes installation as user and service runs as user.

set shell := ["fish", "-c"]

systemd_folder := "~/.config/systemd/user"
service_name := "dlna-media-server.service"
binary := "dlna-media-server"

# Clean build artifacts
clean:
    cargo clean

# Run code checks
check:
    cargo clippy

# Build the binary in release mode
build: check
    cargo b --release

# Media folder is relative to users $HOME.
setup_systemd media_folder:
    #!/usr/bin/fish
    if not test -d {{ systemd_folder }}
        echo "Installing systemd configuration"
        mkdir -p {{ systemd_folder }}
    end
    if not test -f {{ systemd_folder }}/{{ service_name }}
        echo "Creating {{ service_name }}"
        cp {{ service_name }} {{ systemd_folder }}
        sed -i -e 's|@@MEDIA_FOLDER@@|{{ media_folder }}|g' {{ systemd_folder }}/{{ service_name }}
        systemctl --user daemon-reload
        systemctl --user enable {{ service_name }}
    end

# Installs the binary and systemd service. The `media_folder` path is relative to $HOME
install media_folder: (setup_systemd media_folder) build && restart_service
    cargo install --path .

# Uninstall service and binary
uninstall:
    systemctl --user stop {{ service_name }}
    systemctl --user disable {{ service_name }}
    rm {{ systemd_folder }}/{{ service_name }}
    cargo remove {{ binary }}

# Restart the user systemd service
restart_service:
    systemctl --user restart {{ service_name }}
