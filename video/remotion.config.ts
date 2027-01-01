import { Config } from "@remotion/cli/config";

Config.setRspack(true);
Config.setVideoImageFormat("jpeg");
Config.setOverwriteOutput(true);
Config.setChromiumOpenGlRenderer("angle");
// files that download and play on a phone: standard 8-bit video range, about 25 MB for a minute
Config.setPixelFormat("yuv420p");
Config.setColorSpace("bt709");
Config.setCrf(20);
Config.setEncodingMaxRate("3M");
Config.setEncodingBufferSize("6M");
