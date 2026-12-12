# Design notes (ฉบับ Laravel Rust)

การตัดสินใจเชิง design ของฉบับ Laravel Rust ที่แยกออกมาจาก requirements (SRS LR 1.1)
เอกสารนี้บอกว่า **จะทำอย่างไร** และ **ทำไม**

ทั้งสองฉบับใช้ PostgreSQL ร่วมกัน ตั้งแต่ Phase 1 ให้ Laravel Rust เป็นเจ้าของ migration ของตารางร่วม การตัดสินใจนี้แทนข้อกำหนดเรื่องผู้สร้าง schema ใน SRS LR 1.1 §1.8 และ §6.2 ส่วน contract ของข้อมูลอ้างอิงเอกสารต่อไปนี้
- [shared-database.md](https://github.com/psrisuphan/openDX/blob/master/docs/designs/shared-database.md): กฎที่ทั้งสองฉบับต้องทำเหมือนกัน
- [data-model.md](https://github.com/psrisuphan/openDX/blob/master/docs/designs/data-model.md): schema ของทุกตาราง

## 1. Stack และเวอร์ชัน

- Laravel Rust 0.x (beta) ระบุเวอร์ชันให้แน่นอนใน `Cargo.toml` และ `Cargo.lock` ต้อง commit
- Rust 1.99 ขึ้นไป, Node.js สำหรับ build frontend (Vite), React + TypeScript ผ่าน Inertia
- โปรเจกต์ใช้ starter ของ Laravel Rust v0.3.0 ดูการติดตั้งและคำสั่ง `npm run dev` ใน [README](../../README.md#local-development)

## 2. Database ร่วม: สิ่งที่โค้ดฝั่งนี้ต้องทำ

| เรื่อง | วิธีทำ |
|---|---|
| Migration | Laravel Rust สร้างและแก้ตารางร่วมด้วย `cargo run -- migrate` หรือ binary รุ่นที่จะ deploy ฉบับ .NET ใช้ EF Core map ตารางชุดเดียวกัน การ deploy รัน migration หนึ่งครั้งก่อนอัปเดตแอป |
| Model | ใช้ชื่อ column ตาม data-model.md และ UUID v7 จากฝั่งแอป สำหรับ query ที่ต้องใช้ PostgreSQL โดยตรงให้ map ผลลัพธ์ด้วย `db::FromRow` |
| `effective_at` | อ่านได้อย่างเดียว ห้ามเขียน (generated column) |
| `normalized_email`, `normalized_name` | เขียนทุกครั้งที่เขียน `email` หรือ `name` ด้วยตัวพิมพ์เล็ก |
| Concurrency (NFR-09) | ส่งค่า `xmin` ไปกับหน้าแก้ไขเป็น `version` ตอนบันทึกใช้ raw SQL `UPDATE ... WHERE id = $1 AND xmin = $2::xid` ถ้าไม่มีแถวถูกแก้ ให้ส่งกลับเป็นข้อผิดพลาดของฟอร์ม (ไม่ใช้ 409) |
| ค้นหา (FR-RP-05, FR-RP-08) | `col("title").like(...)` ซึ่งเป็น `ILIKE` บน PostgreSQL ส่วนการค้นใน `tags` ใช้ raw SQL กับ `unnest(tags)` เหมือนฉบับ .NET |
| Lazy processing (BR-06) | ใช้กฎเดียวกับฉบับ .NET ทุกข้อ ([design-notes ของฉบับนั้น](https://github.com/psrisuphan/openDX/blob/master/docs/designs/design-notes.md)) unique index กันงวดซ้ำเมื่อทั้งสองแอปทำงานพร้อมกัน |

## 3. Authentication

- **Login ด้วย username (FR-AU-03):** ไม่ใช้ `auth.attempt` เพราะรับ email และใช้ bcrypt ขั้นตอนคือ:
  1. ตรวจ rate limit ต่อ IP ด้วย `Throttle` (10 ครั้งต่อนาที, BR-10)
  2. หา user จาก username (ตัวพิมพ์เล็ก) และตรวจ `lockout_end`
  3. Verify รหัสผ่านด้วยฟังก์ชัน PBKDF2 ที่เขียนเอง (หัวข้อถัดไป)
  4. สำเร็จ: ตั้ง `failed_login_count = 0` แล้วเรียก `auth.login(&user)` ซึ่งออก session ID ใหม่ให้
  5. ไม่สำเร็จ: เพิ่ม `failed_login_count` ครบ 5 ครั้งตั้ง `lockout_end = now + 5 นาที` และตอบข้อความเดียวกันทุกกรณี
- **Password hash:** module เล็ก ๆ ที่ hash และ verify รูปแบบ ASP.NET Core Identity v3 ด้วย RFC 2898 PBKDF2 บน crate `hmac`, `sha1`, `sha2`, `base64`, `subtle` และ `rand` โดยอ่าน PRF, จำนวนรอบ และความยาว salt จาก header ของค่า hash ไม่ใช้ `hash::make` และ `auth.update_password` เพราะเป็น bcrypt และไม่ใช้ `laravel::hash::Password` เพราะจำกัดที่ 72 byte (ต่ำกว่า FR-VA-08)
- **Session:** `SESSION_DRIVER=database`, `SESSION_LIFETIME=43200` (30 วัน นับจากการใช้งานล่าสุด), `SESSION_SAME_SITE=lax`, `SESSION_SECURE_COOKIE=true` ไม่เปิด remember me
- **Logout ทุกอุปกรณ์และเปลี่ยนรหัสผ่าน:** ทำกับทั้ง `sessions` และ `refresh_tokens` ตาม [shared-database.md](https://github.com/psrisuphan/openDX/blob/master/docs/designs/shared-database.md) หัวข้อ 2 ไม่พึ่ง fingerprint ของ framework
- **Rate limiting store:** ใช้ cache แบบ database (memory ใช้ได้เฉพาะตอนพัฒนา)

## 4. การโหลดข้อมูลของหน้า (Inertia)

ใช้ความสามารถที่มีในตัวเพื่อลดขนาดข้อมูลและเวลาที่ผู้ใช้รอ ไม่ต้องเพิ่ม infrastructure

| หน้าจอ | วิธี |
|---|---|
| ทุกหน้า | จำนวนบน badge (FR-NT-01) และรายการ category ส่งเป็น shared props แบบ `inertia::once` ส่งครั้งเดียว ไม่ส่งซ้ำทุกครั้งที่เปลี่ยนหน้า |
| SCR-03 หน้ารายการ | ใช้ `inertia::scroll` กับ cursor pagination ครั้งละ 30 รายการ (FR-TX-10) เปลี่ยนช่วงเวลาหรือค้นหาด้วย partial reload (`router.reload({ only: [...] })`) |
| SCR-04 สรุปยอด | ส่งยอดรวมทันที ส่วนข้อมูลของ pie chart ใช้ `inertia::defer` ให้หน้าแสดงก่อนแล้วโหลดตามมา |
| SCR-06 รายละเอียดรายการ | ออก signed URL (`storage::temporary_url`, อายุ 10 นาที) ใน props เฉพาะเมื่อรายการมีรูป |
| เมนูหลัก | ใช้ prefetch บน `Link` ของหน้ารายการ สรุปยอด และการตั้งค่า |

## 5. Deploy และ performance

- **Container image:** build แบบ multi-stage ขั้นแรก `cargo build --release` และ `npm run build` ขั้นสุดท้ายเหลือแค่ binary กับ asset บน image ขนาดเล็ก (เช่น `debian:bookworm-slim` หรือ distroless) image ที่เล็กช่วยให้ cold start เร็วขึ้น (NFR-11)
- **Connection pool:** `DB_MAX_CONNECTIONS=3` ถึง `5` ผลรวมกับ pool ของฉบับ .NET ต้องไม่เกินที่ผู้ให้บริการ database อนุญาต ถ้าต่อผ่าน pooler แบบ transaction mode ใส่ `statement_cache_capacity=0` ใน URL
- **Hosting:** ใช้ hosting แบบ managed ที่ scale-to-zero ได้ (ไม่ทำ self-hosting) ตั้ง `SERVER_HOST=0.0.0.0` และ `trust_proxies` ตาม load balancer ของผู้ให้บริการ health check ใช้ `/up`
- **วัดผล NFR-11 ในเฟส 7:** วัด p95 ของ request ปกติ (เป้า 200 ms) และเวลาของ request แรกหลัง cold start ทั้งของ app และ database (เป้าประมาณ 5 วินาที) ถ้า database แบบ serverless ใช้เวลาเริ่มนาน ให้ทบทวนเป้าใน SRS
- **Log:** `LOG_FORMAT=json` มี request id ในทุกบรรทัดอยู่แล้ว (NFR-13) ห้าม log ค่า password, session ID และ CSRF token

## 6. งานตามเวลา (BR-06)

- ไม่ใช้ `schedule:run` กับ cron เพราะ hosting หยุดทำงานเมื่อไม่มีผู้ใช้
- สร้างงวด recurring และล้าง Trash ตอน login และตอนเปิดหน้าที่เกี่ยวข้อง (lazy processing) เหมือนฉบับ .NET

## 7. PWA และ i18n

- PWA (NFR-02): สร้าง Web App Manifest และ service worker จากขั้นตอน build ของ Vite (เช่น `vite-plugin-pwa`) ไม่มี offline mode
- i18n (NFR-03): แปลข้อความที่ฝั่ง React ชื่อของ default category แสดงตาม key (FR-CA-01) ด้วยชุดคำแปลเดียวกับฉบับ .NET

## 8. ต้องตรวจตอนพัฒนา (ยังไม่ได้ยืนยันจากเอกสารของ framework)

| เฟส | เรื่องที่ต้องตรวจ | สถานะ / วิธีแก้ |
|---|---|---|
| 1 | Model map `numeric(9,2)` กับชนิด decimal ของ Rust ได้หรือไม่ | ตรวจแล้ว: อ่านและเขียนผ่าน raw SQL เป็น text พร้อมตรวจค่าแบบจำนวนเต็มสตางค์ |
| 2 | `User` derive ใช้ column `password_hash` ได้หรือไม่ | ตรวจแล้ว: implement `Authenticatable` กับ `laravel::hash::PasswordHash` ตรง ๆ (redacted, ไม่ serialize, ไม่บังคับรูปแบบ bcrypt) และใช้ `Option<String>` ใน input ที่ตั้งชื่อ `password`/`current_password`/`password_confirmation` |
| 2 | Session store เขียน `user_id` ชนิด `uuid` ได้หรือไม่ และ column ของ `sessions` ตรงกับที่ framework คาดไว้หรือไม่ | ตรวจแล้ว: `DatabaseStore` bind `user_id` เป็น `uuid` ได้ตรง ๆ และ bind `last_activity` เป็น `timestamptz` จึงสร้าง migration `sessions` เองแทน `laravel::session::table!()` |
| 5 | Model map `text[]` กับ `Vec<String>` ได้หรือไม่ | ตรวจแล้ว: `Vec<String>` bind เป็น JSON จึงอ่านด้วย `to_jsonb(t.tags)` เข้า `#[db(json)] Vec<String>` และเขียนด้วย `ARRAY(SELECT jsonb_array_elements_text(({tags})::jsonb))` (หมายเหตุ: การตรวจซ้ำใช้ `str::to_lowercase()` ของ Rust ส่วนการกรอง tag ใช้ `lower()` ของ PostgreSQL ตาม `data-model.md` ซึ่งตรงกันสำหรับภาษาไทยและ ASCII/Latin และอาจต่างกันในอักขระพิเศษบางตัวเช่น `ß`, `İ`) |
