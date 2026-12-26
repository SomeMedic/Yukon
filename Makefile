.PHONY: build check-build test-build

build:
	@python3 -IB scripts/build-yukon-macos.py

check-build:
	@python3 -IB scripts/build-yukon-macos.py --check

test-build:
	@python3 -IB scripts/build-yukon-macos_test.py
