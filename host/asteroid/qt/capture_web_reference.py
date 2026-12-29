from pathlib import Path
from playwright.sync_api import sync_playwright
import json,mimetypes,hashlib,os,sys
from urllib.parse import urlsplit,unquote
r=Path(sys.argv[1]).resolve()
out=Path(sys.argv[2]);out.mkdir(parents=True,exist_ok=True)
rows=json.loads((r/'web-build-results.json').read_text())
with sync_playwright() as p:
 b=p.chromium.launch(executable_path=os.environ['EXACT_CHROMIUM_EXECUTABLE'],headless=True)
 for row in rows:
  if not row['index_exists']: continue
  app=r/row['output']; row['runtime']=[]
  for width,height in [(240,240)]+([(390,844)] if row['app'] in ['hello','apple-gestures','chronobounce','navigation-forms','apple-alerts','apple-appearance','apple-list','apple-tabs','apple-vectors'] else []):
   ctx=b.new_context(viewport={'width':width,'height':height},device_scale_factor=1,has_touch=True,is_mobile=True)
   page=ctx.new_page(); errors=[]
   page.on('pageerror',lambda e:errors.append(str(e)))
   def handle(route):
    url=urlsplit(route.request.url)
    if url.netloc!='exact-reference.invalid': return route.abort()
    path=(app/unquote(url.path.lstrip('/'))).resolve()
    if path.is_dir(): path=path/'index.html'
    if not path.is_relative_to(app) or not path.is_file(): return route.fulfill(status=404,body='Not found')
    route.fulfill(status=200,path=str(path),content_type=mimetypes.guess_type(path.name)[0] or 'application/octet-stream')
   page.route('**/*',handle)
   name=row['app'].replace('/','__')+f'-{width}x{height}.png'
   try:
    page.goto('https://exact-reference.invalid/',wait_until='load',timeout=10000)
    page.screenshot(path=str(out/name),timeout=5000,animations='disabled')
    metrics=page.evaluate('''()=>({innerWidth,innerHeight,scrollWidth:document.documentElement.scrollWidth,scrollHeight:document.documentElement.scrollHeight,textLength:document.body.innerText.length,buttons:document.querySelectorAll('button').length,links:document.querySelectorAll('a').length})''')
    row['runtime'].append({'viewport':[width,height],'scope':'actual Chromium DOM; not native watch','file':name,'sha256':hashlib.sha256((out/name).read_bytes()).hexdigest(),'metrics':metrics,'page_errors':errors})
   except Exception as e: row['runtime'].append({'viewport':[width,height],'status':'blocked','error':str(e)})
   ctx.close()
  print(row['app'],len(row['runtime']),flush=True)
  (out/'web-runtime-results.json').write_text(json.dumps(rows,indent=2))
 b.close()
