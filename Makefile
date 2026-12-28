.PHONY: build check-build test-build dmg package-dmg test-dmg

build:
	@python3 -IB scripts/build-yukon-macos.py

check-build:
	@python3 -IB scripts/build-yukon-macos.py --check

test-build:
	@python3 -IB scripts/build-yukon-macos_test.py

dmg: build

dmg package-dmg:
	@python3 -IB scripts/package-yukon-macos.py

test-dmg:
	@python3 -IB scripts/package-yukon-macos_test.py
