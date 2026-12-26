// Run only on a fresh isolated verify_ui.py test profile with synthetic links.
const fs=require("node:fs"),path=require("node:path"),vm=require("node:vm");
const dir=process.argv[2];
if(!dir || !fs.readFileSync(path.join(dir,"verify.log"),"utf8").includes("RESTORED")) throw Error("Expected a complete QA profile");
const chapters=vm.runInNewContext(fs.readFileSync("ui/guide.js","utf8")+";chapters");
const images={};
for(const [,key] of chapters)images[key]=fs.readFileSync(path.join(dir,key+".png")).toString("base64");
fs.writeFileSync("ui/help-images.json", JSON.stringify(images,null,1)+"\n");
