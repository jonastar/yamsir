#!/bin/bash

# https://github.com/MaxPixelStudios/MinecraftDecompiler/releases/tag/v3.3.2

VERSION=1.21.10
TMP_DIR=/tmp/minecraft_decompiler_temp
java -jar MinecraftDecompiler.jar --version $VERSION --side SERVER --decompile --decompiled-output decompiled/${VERSION} --temp $TMP_DIR

rm -rf downloads
rm -rf output