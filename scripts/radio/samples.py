"""Fetches the recordings that eng.py plays from (samples.txt): Versilian Community Sample Library, CC0.   python samples.py FOLDER"""
import os, sys, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor
out, files = sys.argv[1], open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'samples.txt')).read().splitlines()
def one(p):
    f = os.path.join(out, os.path.basename(p))
    if not os.path.exists(f):
        b = urllib.request.urlopen('https://raw.githubusercontent.com/sgossner/VCSL/master/' + urllib.parse.quote(p), timeout=60).read()
        with open(f, 'wb') as o: o.write(b)
os.makedirs(out, exist_ok=True)
list(ThreadPoolExecutor(12).map(one, files)); print(len(files), 'recordings')
