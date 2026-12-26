"""Only this small standard-library XML decoder is shared by the offline cases."""
import json
import sys
import xml.etree.ElementTree as XML

ATOM = "{http://www.w3.org/2005/Atom}"
COUNT = "{http://vaemendis.net/opds-pse/ns}count"


def decode(text):
    if "<!" in text:
        return None
    try:
        feed = XML.fromstring(text)
    except XML.ParseError:
        return None
    if feed.tag != ATOM + "feed":
        return None

    for child in feed.iter():
        local = child.tag.split("}")[-1]
        if local in {"link", "entry", "author", "title", "name"} and child.tag != ATOM + local:
            return None

    def row(node):
        return {
            "title": node.findtext(ATOM + "title"),
            "links": [
                {**link.attrib, "pages": link.get(COUNT)}
                for link in node.findall(ATOM + "link")
            ],
        }

    return {
        **row(feed),
        "author": feed.findtext(ATOM + "author/" + ATOM + "name"),
        "entries": [row(entry) for entry in feed.findall(ATOM + "entry")],
    }


print(json.dumps([decode(text) for text in json.load(sys.stdin)]))
