#!/bin/bash

# check if the MinecraftServer.jar file exists
if [ ! -f MinecraftServer.jar ]; then
    echo "MinecraftServer.jar not found!"
    exit 1
fi

rm -rf generated

java -DbundlerMainClass="net.minecraft.data.Main" -jar MinecraftServer.jar --reports

rm -rf versions
rm -rf logs
rm -rf libraries
rm -rf .cache
rm -rf generated/.cache