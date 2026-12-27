const {chromium}=require('playwright');const jobs=require('/tmp/pm/jobs.json');
(async()=>{const b=await chromium.launch();for(const [p,o,w,h] of jobs){const pg=await b.newPage({viewport:{width:w,height:h}});await pg.goto('file://'+p);await pg.waitForTimeout(300);await pg.screenshot({path:o});await pg.close();console.log(o)}await b.close()})()
