%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none

Name:           kernel-pspi
Version:        %{kversion}
Release:        %{krelease}
Summary:        Raspberry Pi kernel for PSPi Atomic
License:        GPL-2.0-only
URL:            https://github.com/raspberrypi/linux
AutoReqProv:    no
Provides:       kernel = %{version}-%{release}
Provides:       kernel-core = %{version}-%{release}
Provides:       kernel-modules = %{version}-%{release}
Provides:       kernel-modules-core = %{version}-%{release}

%description
Raspberry Pi downstream kernel with the PSPi patches, device trees and
overlays, for the CM4 and CM5.

%install
cp -a %{stage}/. %{buildroot}/

%files
/usr/lib/modules/%{kver}
/usr/lib/pspi/dtb
%license /usr/share/licenses/kernel-pspi
