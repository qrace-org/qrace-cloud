-- The real device, if the request is about its digital twin. The device may be gone before the request.
ALTER TABLE requests ADD COLUMN twin_of TEXT;
